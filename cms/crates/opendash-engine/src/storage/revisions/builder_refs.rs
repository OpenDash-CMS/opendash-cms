use std::collections::{BTreeSet, HashMap};

use opendash_core::builder::{BlockNode, BuilderDocument};
use opendash_core::content::FieldRole;
use opendash_core::field_schema::SelectOptionsSource;
use opendash_core::registry::{DeclarationState, ProviderStatus};
use opendash_core::revisions::{
    MissingBlockTypeRef, MissingDynamicOptionRef, MissingListRef, MissingRefsReport,
};
use serde_json::Value;
use sqlx::SqliteConnection;

use crate::error::ApiResult;
use crate::storage::builder::pattern_ids_with_schemas;
use crate::storage::fields::collect_all_options_sources_with_paths;
use crate::storage::menu::extract_declared_menu_slots;

use super::custom_field_refs::inspect_field_map_refs;
use super::ref_cache::InspectionCaches;
use super::snapshot_queries::LiveEntryState;

fn parse_positive_i64(val: Option<&Value>) -> Option<i64> {
    val.and_then(|v| {
        v.as_i64()
            .or_else(|| v.as_str().and_then(|s| s.trim().parse::<i64>().ok()))
    })
    .filter(|&id| id > 0)
}

fn collect_live_nodes<'a>(nodes: &'a [BlockNode], out: &mut HashMap<&'a str, &'a BlockNode>) {
    for node in nodes {
        out.insert(node.id.as_str(), node);
        collect_live_nodes(&node.children, out);
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) async fn inspect_builder_doc_refs(
    conn: &mut SqliteConnection,
    cache: &mut InspectionCaches,
    _live: &LiveEntryState,
    doc: &BuilderDocument,
    live_doc: Option<&BuilderDocument>,
    caller_role: FieldRole,
    allowed_context_fields: &[String],
    report: &mut MissingRefsReport,
) -> ApiResult<()> {
    let pattern_ids = pattern_ids_with_schemas(doc, &cache.schemas);
    for pid in pattern_ids {
        if !cache.pattern_ok(&mut *conn, pid).await? {
            report.missing_pattern_ids.push(pid);
        }
    }

    let mut live_nodes: HashMap<&str, &BlockNode> = HashMap::new();
    if let Some(live) = live_doc {
        collect_live_nodes(&live.blocks, &mut live_nodes);
    }

    let mut stack: Vec<(&BlockNode, Option<Vec<String>>)> =
        doc.blocks.iter().rev().map(|n| (n, None)).collect();
    while let Some((node, enclosing_list_types)) = stack.pop() {
        let canonical = node.block_id.as_str();
        let prev_node = live_nodes.get(node.id.as_str()).copied();
        let preserved = prev_node
            .is_some_and(|prev| prev.block_id.as_str() == canonical && prev.props == node.props);
        let Some(entry) = cache.schemas.get(canonical).cloned() else {
            if !preserved {
                report.missing_block_types.push(MissingBlockTypeRef {
                    node_id: node.id.clone(),
                    block_id: node.block_id.clone(),
                    reason: "unknown_block_type".to_owned(),
                });
            }
            continue;
        };
        if entry.status != ProviderStatus::Active
            || entry.declaration_state != DeclarationState::Declared
        {
            if !preserved {
                report.missing_block_types.push(MissingBlockTypeRef {
                    node_id: node.id.clone(),
                    block_id: node.block_id.clone(),
                    reason: "provider_inactive".to_owned(),
                });
            }
            continue;
        }
        let is_manual_list = canonical == "core/list"
            && node.props.get("query_mode").and_then(Value::as_str) == Some("manual");
        let child_list_types = if canonical == "core/list" {
            if is_manual_list {
                let mut cpts = std::collections::BTreeSet::new();
                if let Some(items) = node.props.get("include_ids").and_then(Value::as_array) {
                    for item in items.iter().take(24) {
                        if let Some(id) = parse_positive_i64(Some(item))
                            && let Some((tk, _)) = cache.entry_info(&mut *conn, id).await?
                        {
                            cpts.insert(tk);
                        }
                    }
                }
                Some(cpts.into_iter().collect::<Vec<_>>())
            } else {
                let tk = node
                    .props
                    .get("type_key")
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .unwrap_or("post");
                Some(vec![tk.to_owned()])
            }
        } else {
            enclosing_list_types.clone()
        };
        for child in node.children.iter().rev() {
            stack.push((child, child_list_types.clone()));
        }

        if node.block_id == "core/contact-form" {
            let fid_opt = parse_positive_i64(node.props.get("form_id"));
            let fslug_opt = node
                .props
                .get("form_slug")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty());
            if let Some(fid) = fid_opt {
                if !cache.form_ok(&mut *conn, fid, false).await? {
                    let has_slug = match fslug_opt {
                        Some(slug) => cache.form_slug_ok(&mut *conn, slug).await?,
                        None => false,
                    };
                    if !has_slug {
                        report.missing_contact_form_ids.push(fid);
                    }
                }
            } else if let Some(slug) = fslug_opt
                && !cache.form_slug_ok(&mut *conn, slug).await?
            {
                report
                    .missing_dynamic_options
                    .push(MissingDynamicOptionRef {
                        source: "contact_form_slugs".to_owned(),
                        value: slug.to_owned(),
                        field_path: node.id.clone(),
                    });
            }
        }

        if canonical == "core/list" && !is_manual_list {
            if let Some(type_key) = node
                .props
                .get("type_key")
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())
                && !cache.cpt_ok(&mut *conn, type_key).await?
            {
                report.missing_list_refs.push(MissingListRef {
                    node_id: node.id.clone(),
                    reason: format!("inactive_cpt:{type_key}"),
                });
            }
            let mut list_term_ids = Vec::new();
            if let Some(arr) = node.props.get("term_ids").and_then(Value::as_array) {
                for item in arr {
                    if let Some(tid) = parse_positive_i64(Some(item)) {
                        list_term_ids.push(tid);
                    }
                }
            }
            for tid in list_term_ids {
                let exists: i64 =
                    sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM taxonomy_terms WHERE id = ?)")
                        .bind(tid)
                        .fetch_one(&mut *conn)
                        .await?;
                if exists == 0 {
                    report.missing_list_refs.push(MissingListRef {
                        node_id: node.id.clone(),
                        reason: format!("missing_term:{tid}"),
                    });
                }
            }
        }

        let prev_block_vals = prev_node
            .filter(|prev| prev.block_id.as_str() == canonical)
            .map(|prev| &prev.props);
        let effective_specs: Vec<_>;
        let inspect_specs = if is_manual_list {
            effective_specs = entry
                .descriptor
                .schema
                .fields
                .iter()
                .filter(|f| f.key != "term_ids")
                .cloned()
                .collect();
            &effective_specs
        } else {
            &entry.descriptor.schema.fields
        };
        let block_specs = &entry.descriptor.schema.fields;
        inspect_field_map_refs(
            &mut *conn,
            cache,
            inspect_specs,
            &node.props,
            inspect_specs,
            &node.props,
            true,
            None,
            Some((node.id.as_str(), node.block_id.as_str())),
            None,
            prev_block_vals,
            report,
        )
        .await?;

        if !preserved
            && node.block_id == "core/button"
            && node.props.get("link_source").and_then(Value::as_str) == Some("option")
        {
            let opt_key = node
                .props
                .get("option_key")
                .and_then(Value::as_str)
                .map(str::trim)
                .unwrap_or("");
            if !opendash_core::builder::valid_button_option_key(opt_key)
                || !cache
                    .public_url_option_keys(&mut *conn)
                    .await?
                    .contains(opt_key)
            {
                report
                    .missing_dynamic_options
                    .push(MissingDynamicOptionRef {
                        source: "theme_options".to_owned(),
                        value: opt_key.to_owned(),
                        field_path: "option_key".to_owned(),
                    });
            }
        }

        if !preserved && node.block_id != "core/template-part" {
            let mut opts = Vec::new();
            collect_all_options_sources_with_paths(block_specs, &node.props, None, &mut opts);
            let effective_fields_override = match enclosing_list_types.as_deref() {
                Some(type_keys) => {
                    let mut merged = std::collections::BTreeSet::new();
                    for tk in type_keys {
                        if let Some(fields) = cache
                            .public_context_fields_for_cpt(&mut *conn, tk, caller_role)
                            .await?
                        {
                            merged.extend(fields);
                        }
                    }
                    Some(merged.into_iter().collect::<Vec<_>>())
                }
                None => None,
            };
            let effective_fields = effective_fields_override
                .as_deref()
                .unwrap_or(allowed_context_fields);
            inspect_dynamic_options(&mut *conn, cache, &opts, effective_fields, report).await?;
        }
    }
    Ok(())
}

async fn inspect_dynamic_options(
    conn: &mut SqliteConnection,
    cache: &mut InspectionCaches,
    opts: &[(String, SelectOptionsSource, Vec<String>)],
    allowed_context_fields: &[String],
    report: &mut MissingRefsReport,
) -> ApiResult<()> {
    const CORE_CONTEXT_FIELDS: &[&str] = &["title", "slug", "url", "cover_url"];
    for (field_path, source, selected) in opts {
        match source {
            SelectOptionsSource::Patterns => {}
            SelectOptionsSource::ContactForms => {
                for raw in selected {
                    if let Ok(fid) = raw.parse::<i64>() {
                        if !cache.form_ok(&mut *conn, fid, true).await? {
                            report.missing_contact_form_ids.push(fid);
                        }
                    } else {
                        report
                            .missing_dynamic_options
                            .push(MissingDynamicOptionRef {
                                source: "contact_forms".to_owned(),
                                value: raw.clone(),
                                field_path: field_path.clone(),
                            });
                    }
                }
            }
            SelectOptionsSource::Menus => {
                for val in selected {
                    if !cache.menu_ok(&mut *conn, val).await? {
                        report
                            .missing_dynamic_options
                            .push(MissingDynamicOptionRef {
                                source: "menus".to_owned(),
                                value: val.clone(),
                                field_path: field_path.clone(),
                            });
                    }
                }
            }
            SelectOptionsSource::MenuSlots => {
                let slots: BTreeSet<String> = match cache.ensure_manifest(&mut *conn).await? {
                    Some(m) => serde_json::to_string(m)
                        .ok()
                        .map(|raw| extract_declared_menu_slots(&raw))
                        .unwrap_or_default()
                        .into_iter()
                        .collect(),
                    None => BTreeSet::new(),
                };
                for val in selected {
                    if !slots.contains(val) {
                        report
                            .missing_dynamic_options
                            .push(MissingDynamicOptionRef {
                                source: "menu_slots".to_owned(),
                                value: val.clone(),
                                field_path: field_path.clone(),
                            });
                    }
                }
            }
            SelectOptionsSource::ContentTypes => {
                for val in selected {
                    if !cache.cpt_ok(&mut *conn, val).await? {
                        report
                            .missing_dynamic_options
                            .push(MissingDynamicOptionRef {
                                source: "content_types".to_owned(),
                                value: val.clone(),
                                field_path: field_path.clone(),
                            });
                    }
                }
            }
            SelectOptionsSource::Taxonomies => {
                for val in selected {
                    if !cache.tax_declared(&mut *conn, val).await? {
                        report
                            .missing_dynamic_options
                            .push(MissingDynamicOptionRef {
                                source: "taxonomies".to_owned(),
                                value: val.clone(),
                                field_path: field_path.clone(),
                            });
                    }
                }
            }
            SelectOptionsSource::ContextFields => {
                for val in selected {
                    let ok = CORE_CONTEXT_FIELDS.contains(&val.as_str())
                        || allowed_context_fields.iter().any(|k| k == val);
                    if !ok {
                        report
                            .missing_dynamic_options
                            .push(MissingDynamicOptionRef {
                                source: "context_fields".to_owned(),
                                value: val.clone(),
                                field_path: field_path.clone(),
                            });
                    }
                }
            }
            SelectOptionsSource::TemplateParts => {
                for val in selected {
                    if !cache.template_part_ok(&mut *conn, val).await? {
                        report
                            .missing_dynamic_options
                            .push(MissingDynamicOptionRef {
                                source: "template_parts".to_owned(),
                                value: val.clone(),
                                field_path: field_path.clone(),
                            });
                    }
                }
            }
        }
    }
    Ok(())
}
