//! Single-entry term fields. The caller owns the same read snapshot that selected
//! the published entry (or authorized preview) and its eligible, ordered terms.
use std::collections::BTreeMap;
use std::sync::Arc;

use opendash_core::{
    content::{EffectiveTermSchema, FieldGroupDomain, FieldRole},
    field_schema::{
        FieldContext, FieldSpec, FieldType, HydrationVisibility, default_value_for_field_spec,
        validate_field_value,
    },
};
use serde_json::{Map, Value};
use sqlx::{FromRow, Row, Sqlite, Transaction};

use super::public_term_specs;
use crate::{
    content_render::{EntryView, PublicTermView},
    error::ApiResult,
    storage::{
        content::{AttachedGroupRow, decode_attached_groups},
        entries::ContentEntryRecord,
        taxonomy,
    },
};

const MAX_KINDS: usize = 16;
const MAX_GROUPS: i64 = 64;
const INPUT_TERM: i64 = 256 * 1024;
const INPUT_TOTAL: i64 = 2 * 1024 * 1024;
const OUTPUT_TERM: usize = 64 * 1024;
const OUTPUT_TOTAL: usize = 256 * 1024;

#[derive(Debug, Default, PartialEq, Eq)]
pub struct TermBinding {
    pub fields: Map<String, Value>,
    pub repeaters: BTreeMap<String, BTreeMap<String, FieldType>>,
    pub issue: Option<&'static str>,
}

#[derive(Default)]
pub struct LinkedTerms(BTreeMap<String, (i64, TermBinding)>);

impl LinkedTerms {
    pub fn attach(self, entry: &mut EntryView) {
        for (kind, (id, binding)) in self.0 {
            if let Some(first) = entry
                .terms
                .get_mut(&kind)
                .and_then(|terms| terms.first_mut())
                && first.id == id
                && first.kind == kind
            {
                first.binding = Some(Arc::new(binding));
            }
        }
    }
}

fn leaf(spec: &FieldSpec) -> bool {
    !spec.is_withdrawn()
        && (HydrationVisibility::ContentPublic {
            max_view_role: FieldRole::Editor,
        })
        .allows(spec)
        && matches!(
            spec.field_type,
            FieldType::Text
                | FieldType::Textarea
                | FieldType::Boolean
                | FieldType::Number
                | FieldType::Link
        )
}

pub(in crate::storage) fn repeater_keys(spec: &FieldSpec) -> BTreeMap<String, FieldType> {
    spec.fields
        .iter()
        .filter(|s| leaf(s))
        .map(|s| (s.key.clone(), s.field_type))
        .collect()
}

fn scalar(spec: &FieldSpec, raw: &Map<String, Value>) -> Option<Value> {
    let val = raw
        .get(&spec.key)
        .cloned()
        .unwrap_or_else(|| default_value_for_field_spec(spec));
    if val.is_null()
        || validate_field_value(
            spec,
            FieldContext::Term,
            &val,
            true,
            true,
            false,
            None,
            &[],
            &BTreeMap::new(),
            None,
            false,
        )
        .is_err()
    {
        return None;
    }
    match spec.field_type {
        FieldType::Link => {
            let link = crate::field_hydrate::hydrate_link_value(spec, Some(&val));
            (!link.is_null()).then_some(link)
        }
        FieldType::Text | FieldType::Textarea if val.is_string() => Some(val),
        FieldType::Number if val.as_f64().is_some_and(f64::is_finite) => Some(val),
        FieldType::Boolean if val.is_boolean() => Some(val),
        _ => None,
    }
}

fn project(schema: &EffectiveTermSchema, raw: &str) -> TermBinding {
    let Ok(stored) = serde_json::from_str::<Map<String, Value>>(raw) else {
        return failed("binding_data");
    };
    let mut data = TermBinding::default();
    for spec in public_term_specs(schema) {
        if spec.field_type == FieldType::Repeater {
            let keys = repeater_keys(&spec);
            if keys.is_empty() {
                continue;
            }
            data.repeaters.insert(spec.key.clone(), keys);
            let fallback;
            let value = if let Some(v) = stored.get(&spec.key) {
                v
            } else {
                fallback = default_value_for_field_spec(&spec);
                &fallback
            };
            let Some(rows) = value
                .as_array()
                .filter(|a| a.len() <= spec.max_items.unwrap_or(50).min(50))
            else {
                continue;
            };
            let projected = rows
                .iter()
                .filter_map(Value::as_object)
                .map(|row| {
                    Value::Object(
                        spec.fields
                            .iter()
                            .filter(|s| leaf(s))
                            .filter_map(|s| scalar(s, row).map(|v| (s.key.clone(), v)))
                            .collect(),
                    )
                })
                .collect();
            data.fields.insert(spec.key, Value::Array(projected));
        } else if leaf(&spec)
            && let Some(value) = scalar(&spec, &stored)
        {
            data.fields.insert(spec.key, value);
        }
    }
    data
}

fn failed(code: &'static str) -> TermBinding {
    TermBinding {
        issue: Some(code),
        ..Default::default()
    }
}

// All three reads use the same transaction. Measure bytes before transferring
// JSON to Rust, including the cost of a wildcard group on each selected kind.
pub(in crate::storage) async fn linked_terms_in_tx(
    tx: &mut Transaction<'_, Sqlite>,
    record: &ContentEntryRecord,
    terms: &[PublicTermView],
    eligible: &[String],
) -> ApiResult<LinkedTerms> {
    let mut out = LinkedTerms::default();
    for term in terms {
        if eligible.contains(&term.kind) {
            out.0
                .entry(term.kind.clone())
                .or_insert_with(|| (term.id, failed("binding_budget")));
        }
    }
    if out.0.is_empty() {
        return Ok(out);
    }
    let selected: BTreeMap<_, _> = out
        .0
        .iter()
        .take(MAX_KINDS)
        .map(|(k, (id, _))| (k, *id))
        .collect();
    let sizes:Vec<(String,i64,i64,i64)>=sqlx::query_as(
        "SELECT t.kind, length(CAST(t.values_json AS BLOB)), count(g.group_id),
                length(CAST(d.settings_json AS BLOB)) + length(CAST(d.label AS BLOB)) +
                coalesce(sum(length(CAST(g.fields_json AS BLOB)) + length(CAST(g.location_rules_json AS BLOB))
                + length(CAST(g.presentation_json AS BLOB)) + length(CAST(g.title AS BLOB)) + length(CAST(g.description AS BLOB))),0)
         FROM json_each(?) j
         JOIN taxonomy_terms t ON t.id=j.value AND t.kind=j.key
         JOIN entry_terms et ON et.term_id=t.id AND et.entry_id=?
         JOIN content_entries e ON e.id=et.entry_id AND e.locale=t.locale AND e.trashed_at IS NULL
         JOIN site_locales l ON l.code=t.locale AND l.deleted_at IS NULL AND l.enabled=1
           AND (l.is_default=1 OR (SELECT multilingual_enabled FROM site_locales_state WHERE id=1)=1)
         JOIN taxonomy_definitions d ON d.key=t.kind AND d.public=1 AND d.provider_status='active' AND d.declaration_state='declared'
         LEFT JOIN content_field_group_targets a ON a.target_kind='taxonomy_term' AND a.target_key IN (t.kind,'*')
         LEFT JOIN content_field_groups g ON g.group_id=a.group_id AND g.domain='term'
         WHERE t.locale=? AND e.content_type_key=?
         GROUP BY t.kind ORDER BY t.kind")
        .bind(serde_json::to_string(&selected)?).bind(record.id).bind(&record.locale).bind(&record.content_type_key)
        .fetch_all(&mut **tx).await?;
    let mut accepted = BTreeMap::new();
    let mut remaining = INPUT_TOTAL;
    for (kind, raw_size, n, defs) in sizes {
        if n == 0 {
            out.0.remove(&kind);
            continue;
        }
        if raw_size > INPUT_TERM || n > MAX_GROUPS || raw_size + defs > remaining {
            continue;
        }
        remaining -= raw_size + defs;
        accepted.insert(kind.clone(), out.0[&kind].0);
    }
    if accepted.is_empty() {
        return Ok(out);
    }
    let ids = serde_json::to_string(&accepted)?;
    let definitions=sqlx::query(
        "SELECT d.key,d.label,d.hierarchical,d.public,d.settings_json,d.rewrite_base,d.version,d.owner_kind,d.owner_id,
                d.provider_status,d.declaration_state,t.values_json
           FROM json_each(?) j JOIN taxonomy_definitions d ON d.key=j.key
           JOIN taxonomy_terms t ON t.id=j.value AND t.kind=d.key ORDER BY d.key")
        .bind(&ids).fetch_all(&mut **tx).await?;
    let groups=sqlx::query(
        "SELECT g.group_id,g.owner_kind,g.owner_id,g.local_key,g.title,g.description,
                g.fields_json,g.location_rules_json,g.presentation_json,g.active,
                g.default_region,g.default_order,g.collapsible,g.status,g.version,a.association_state,j.key
           FROM json_each(?) j JOIN content_field_group_targets a
             ON a.target_kind='taxonomy_term' AND a.target_key IN (j.key,'*')
           JOIN content_field_groups g ON g.group_id=a.group_id AND g.domain='term'
          ORDER BY j.key,g.group_id")
        .bind(&ids).fetch_all(&mut **tx).await?;
    let mut by_kind = BTreeMap::<String, Vec<AttachedGroupRow>>::new();
    for row in groups {
        by_kind
            .entry(row.try_get(16)?)
            .or_default()
            .push(AttachedGroupRow::from_row(&row)?);
    }
    let mut output = OUTPUT_TOTAL;
    for row in definitions {
        let kind: String = row.try_get(0)?;
        let raw: &str = row.try_get(11)?;
        let Some((_, slot)) = out.0.get_mut(&kind) else {
            continue;
        };
        *slot = failed("binding_schema");
        let Ok(def) = taxonomy::definition(taxonomy::DefinitionRow::from_row(&row)?) else {
            continue;
        };
        let Some(groups) = by_kind.remove(&kind) else {
            continue;
        };
        let Ok(decoded) = decode_attached_groups(groups, FieldGroupDomain::Term) else {
            continue;
        };
        let Ok(schema) = EffectiveTermSchema::assemble(def, decoded) else {
            continue;
        };
        let data = project(&schema, raw);
        let size = serde_json::to_vec(&data.fields)?.len();
        if size > OUTPUT_TERM.min(output) {
            *slot = failed("binding_budget");
            continue;
        }
        output -= size;
        *slot = data;
    }
    Ok(out)
}
