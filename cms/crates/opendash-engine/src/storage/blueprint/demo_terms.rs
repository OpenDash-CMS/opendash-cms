//! V2 portable taxonomy projection (`terms.json`) preparation for export and import.
use super::{
    demo::{Result, Tx, bad},
    demo_fields::rewrite_term_media_values,
    demo_media::Images,
    *,
};
use crate::storage::{
    content::load_field_group_in_tx,
    fields::verify_collected_media_ids_in_conn,
    settings::validate_url_or_link_spec_strict,
    taxonomy::{
        compute_term_schema_token, definition_in_conn, load_effective_term_schema_in_tx,
    },
};
use opendash_core::{
    blueprint::demo::terms::{
        DEMO_TERMS_VERSION, DemoTermGroup, DemoTermRow, DemoTermsSidecar, MAX_TERM_SIDECAR_BYTES,
        MAX_TERM_SIDECAR_TERMS, TermSelection, check_admin_term_patch_size,
        normalize_term_description, parse_sidecar_bytes, validate_portable_term_group,
        validate_sidecar_coverage,
    },
    content::{
        FieldGroupDomain, FieldGroupPresentation, FieldGroupStatus, FieldGroupTargetBinding,
        FieldRole, LocationOp, LocationParam, LocationRule, NormalizedFieldGroup,
        UserFieldGroupInput,
    },
    field_schema::{
        FieldContext, FieldSpec, FieldType, canonicalize_field_specs, collect_media_ids,
        validate_field_values,
    },
    registry::{DeclarationState, ProviderStatus, ResourceOwner},
};
use std::collections::BTreeSet;

pub(super) struct Plan {
    pub sidecar: DemoTermsSidecar,
    pub selection: TermSelection,
    pub canonical_groups: Vec<(UserFieldGroupInput, NormalizedFieldGroup)>,
}

impl Plan {
    pub fn apply_report(&self, report: &mut Value) {
        let desc_count = self
            .sidecar
            .terms
            .iter()
            .filter(|r| r.description.is_some())
            .count();
        let val_count = self
            .sidecar
            .terms
            .iter()
            .filter(|r| r.values.as_ref().is_some_and(|m| !m.is_empty()))
            .count();
        report["counts"]["term_groups"] = json!(self.sidecar.groups.len());
        report["counts"]["term_descriptions"] = json!(desc_count);
        report["counts"]["term_values"] = json!(val_count);
        report["term_selection"] = json!({
            "descriptions": self.selection.descriptions,
            "groups": self.selection.group_selectors(),
        });
    }

    pub fn specs_for_taxonomy(&self, taxonomy: &str) -> Vec<FieldSpec> {
        let mut out = Vec::new();
        for (grp, (_, norm)) in self.sidecar.groups.iter().zip(&self.canonical_groups) {
            if grp.taxonomy == taxonomy {
                out.extend(norm.fields.clone());
            }
        }
        out
    }

    pub async fn prepare_export(
        tx: &mut Tx<'_>,
        bp: &SiteBlueprintV1,
        default_locale: &str,
        images: &Images,
        selection: TermSelection,
    ) -> Result<Self> {
        let selected_taxes = selection.all_taxonomies();
        let explicit = collect_explicit_terms(bp, default_locale, &selected_taxes)?;
        if explicit.len() > MAX_TERM_SIDECAR_TERMS {
            return Err(bad("terms.json.terms"));
        }
        for tax in &selected_taxes {
            check_public_taxonomy(tx, tax, "terms").await?;
        }

        let mut groups_out = Vec::with_capacity(selection.groups.len());
        let mut canonical_groups = Vec::with_capacity(selection.groups.len());
        for (gi, sel_grp) in selection.groups.iter().enumerate() {
            let path = format!("term_groups[{gi}]");
            let gid = format!("user:{}", sel_grp.local_key);
            let rec = load_field_group_in_tx(tx, &gid)
                .await
                .map_err(|_| bad(&path))?
                .ok_or_else(|| bad(&path))?;
            let expected_loc = vec![vec![LocationRule {
                param: LocationParam::TaxonomyTerm,
                op: LocationOp::Eq,
                value: sel_grp.taxonomy.clone(),
            }]];
            let expected_target = vec![FieldGroupTargetBinding {
                target_kind: "taxonomy_term".into(),
                target_key: sel_grp.taxonomy.clone(),
                association_state: DeclarationState::Declared,
            }];
            if rec.owner != ResourceOwner::User
                || rec.status != FieldGroupStatus::Active
                || !rec.active
                || rec.domain != FieldGroupDomain::Term
                || rec.local_key != sel_grp.local_key
                || rec.location != expected_loc
                || rec.targets != expected_target
            {
                return Err(bad(&path));
            }
            let mut fields = rec.fields.clone();
            canonicalize_field_specs(&mut fields);
            let presentation = (rec.presentation != FieldGroupPresentation::default())
                .then_some(rec.presentation);
            let demo_grp = DemoTermGroup {
                taxonomy: sel_grp.taxonomy.clone(),
                local_key: rec.local_key.clone(),
                title: rec.title.clone(),
                description: rec.description.clone(),
                presentation,
                fields,
            };
            let (canonical, norm) = validate_portable_term_group(&demo_grp, &path)
                .map_err(BlueprintApplyError::Validation)?;
            check_url_defaults(&norm.fields, &path)?;
            groups_out.push(demo_grp);
            canonical_groups.push((canonical, norm));
        }

        let mut tokens: BTreeMap<String, String> = BTreeMap::new();
        for tax in &selected_taxes {
            if selection.has_groups(tax) {
                let eff = load_effective_term_schema_in_tx(tx, tax)
                    .await
                    .map_err(|_| bad("terms.json.groups"))?
                    .ok_or_else(|| bad("terms.json.groups"))?;
                tokens.insert(
                    tax.clone(),
                    compute_term_schema_token(&eff, FieldRole::Admin),
                );
            }
        }

        let plan_stub = Self {
            sidecar: DemoTermsSidecar {
                version: DEMO_TERMS_VERSION,
                descriptions: selection.descriptions.clone(),
                groups: groups_out,
                terms: Vec::new(),
            },
            selection: selection.clone(),
            canonical_groups,
        };
        check_group_field_collisions(&plan_stub)?;
        let reverse_keys = images.reverse_smallest_keys();
        let mut rows_out = Vec::with_capacity(explicit.len());

        for (ti, (tax, loc, slug)) in explicit.iter().enumerate() {
            let row_path = format!("terms.json.terms[{ti}]");
            let found: Vec<(i64, String, String)> = sqlx::query_as(
                "SELECT id, description, values_json FROM taxonomy_terms WHERE kind = ? AND locale = ? AND slug = ? LIMIT 2",
            )
            .bind(tax)
            .bind(loc)
            .bind(slug)
            .fetch_all(&mut **tx)
            .await?;
            if found.len() != 1 {
                return Err(bad(&row_path));
            }
            let (_, raw_desc, raw_values_json) = &found[0];
            let description = if selection.has_description(tax) {
                Some(
                    normalize_term_description(raw_desc)
                        .map_err(|_| bad(&format!("{row_path}.description")))?,
                )
            } else {
                None
            };
            let values = if selection.has_groups(tax) {
                let specs = plan_stub.specs_for_taxonomy(tax);
                let allowed_keys: BTreeSet<&str> = specs
                    .iter()
                    .filter(|s| !s.is_ui_only())
                    .map(|s| s.key.as_str())
                    .collect();
                let stored: BTreeMap<String, Value> =
                    serde_json::from_str(raw_values_json).map_err(|_| bad(&row_path))?;
                let mut filtered = BTreeMap::new();
                for (k, v) in stored {
                    if allowed_keys.contains(k.as_str()) {
                        reject_null_value(&v, &format!("{row_path}.values.{k}"))?;
                        filtered.insert(k, v);
                    }
                }
                validate_field_values(&specs, FieldContext::Term, &filtered, None)
                    .map_err(|_| bad(&format!("{row_path}.values")))?;
                check_strict_urls(&specs, &filtered, &format!("{row_path}.values"))?;
                let collected = collect_media_ids(&specs, &filtered);
                verify_collected_media_ids_in_conn(tx, &collected)
                    .await
                    .map_err(|_| bad(&format!("{row_path}.values")))?;
                let token = tokens.get(tax).map(String::as_str).unwrap_or("");
                check_admin_term_patch_size(
                    description.as_deref(),
                    Some(&filtered),
                    token,
                    &row_path,
                )
                .map_err(BlueprintApplyError::Validation)?;
                let mut portable = filtered;
                rewrite_term_media_values(
                    &mut portable,
                    &specs,
                    &images.mapped.media_map,
                    &reverse_keys,
                    true,
                    &format!("{row_path}.values"),
                )?;
                Some(portable)
            } else {
                check_admin_term_patch_size(description.as_deref(), None, "", &row_path)
                    .map_err(BlueprintApplyError::Validation)?;
                None
            };
            rows_out.push(DemoTermRow {
                taxonomy: tax.clone(),
                locale: loc.clone(),
                slug: slug.clone(),
                description,
                values,
            });
        }

        let mut plan = plan_stub;
        plan.sidecar.terms = rows_out;
        let encoded = serde_json::to_vec_pretty(&plan.sidecar).map_err(|_| bad("terms.json"))?;
        if encoded.len() > MAX_TERM_SIDECAR_BYTES {
            return Err(bad("terms.json"));
        }
        validate_sidecar_coverage(&plan.sidecar, bp, default_locale)
            .map_err(BlueprintApplyError::Validation)?;
        Ok(plan)
    }

    pub async fn prepare_import(
        tx: &mut Tx<'_>,
        bp: &SiteBlueprintV1,
        default_locale: &str,
        images: &Images,
        raw_bytes: &[u8],
    ) -> Result<Self> {
        let sidecar =
            parse_sidecar_bytes(raw_bytes).map_err(BlueprintApplyError::Validation)?;
        let selection = validate_sidecar_coverage(&sidecar, bp, default_locale)
            .map_err(BlueprintApplyError::Validation)?;
        for tax in selection.all_taxonomies() {
            check_public_taxonomy(tx, &tax, "terms.json").await?;
        }
        let mut canonical_groups = Vec::with_capacity(sidecar.groups.len());
        for (gi, grp) in sidecar.groups.iter().enumerate() {
            let path = format!("terms.json.groups[{gi}]");
            let (canonical, norm) = validate_portable_term_group(grp, &path)
                .map_err(BlueprintApplyError::Validation)?;
            check_url_defaults(&norm.fields, &path)?;
            canonical_groups.push((canonical, norm));
        }
        let plan = Self {
            sidecar,
            selection,
            canonical_groups,
        };
        check_group_field_collisions(&plan)?;
        let placeholder_token = format!("sha256:{}", "0".repeat(64));
        let empty_rev = BTreeMap::new();
        for (ti, row) in plan.sidecar.terms.iter().enumerate() {
            let row_path = format!("terms.json.terms[{ti}]");
            if let Some(vals) = &row.values {
                let specs = plan.specs_for_taxonomy(&row.taxonomy);
                let mut resolved = vals.clone();
                rewrite_term_media_values(
                    &mut resolved,
                    &specs,
                    &images.mapped.media_map,
                    &empty_rev,
                    false,
                    &format!("{row_path}.values"),
                )?;
                validate_field_values(&specs, FieldContext::Term, &resolved, None)
                    .map_err(|_| bad(&format!("{row_path}.values")))?;
                check_strict_urls(&specs, &resolved, &format!("{row_path}.values"))?;
                check_admin_term_patch_size(
                    row.description.as_deref(),
                    Some(&resolved),
                    &placeholder_token,
                    &row_path,
                )
                .map_err(BlueprintApplyError::Validation)?;
            } else {
                check_admin_term_patch_size(row.description.as_deref(), None, "", &row_path)
                    .map_err(BlueprintApplyError::Validation)?;
            }
        }
        Ok(plan)
    }
}

pub(super) async fn check_public_taxonomy(
    tx: &mut Tx<'_>,
    taxonomy: &str,
    path: &str,
) -> Result<()> {
    let def = definition_in_conn(tx, taxonomy)
        .await
        .map_err(|_| bad(path))?
        .ok_or_else(|| bad(path))?;
    if def.provider_status != ProviderStatus::Active
        || def.declaration_state != DeclarationState::Declared
        || !def.public
    {
        return Err(bad(path));
    }
    Ok(())
}

fn collect_explicit_terms(
    bp: &SiteBlueprintV1,
    default_locale: &str,
    selected_taxes: &BTreeSet<String>,
) -> Result<Vec<(String, String, String)>> {
    let mut all_explicit = BTreeSet::new();
    let mut selected = BTreeSet::new();
    let mut covered_taxes = BTreeSet::new();
    for (i, t) in bp.terms.iter().enumerate() {
        let loc = t.locale.as_deref().unwrap_or(default_locale);
        if loc != default_locale {
            return Err(bad(&format!("terms[{i}].locale")));
        }
        let tuple = (t.taxonomy.clone(), loc.to_owned(), t.slug.clone());
        if !all_explicit.insert(tuple.clone()) {
            return Err(bad(&format!("terms[{i}]")));
        }
        if selected_taxes.contains(&t.taxonomy) {
            covered_taxes.insert(t.taxonomy.clone());
            selected.insert(tuple);
        }
    }
    if covered_taxes != *selected_taxes {
        return Err(bad("terms"));
    }
    Ok(selected.into_iter().collect())
}

fn check_group_field_collisions(plan: &Plan) -> Result<()> {
    let mut keys_by_tax: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    for (grp, (_, norm)) in plan.sidecar.groups.iter().zip(&plan.canonical_groups) {
        let seen = keys_by_tax.entry(grp.taxonomy.as_str()).or_default();
        for spec in &norm.fields {
            if !spec.is_ui_only() && !seen.insert(spec.key.as_str()) {
                return Err(bad("terms.json.groups"));
            }
        }
    }
    Ok(())
}

fn check_url_defaults(specs: &[FieldSpec], path: &str) -> Result<()> {
    for (i, spec) in specs.iter().enumerate() {
        let at = format!("{path}.fields[{i}]");
        if spec.field_type == FieldType::Url
            && let Some(def) = &spec.default
        {
            validate_url_or_link_spec_strict(spec, def).map_err(|_| bad(&format!("{at}.default")))?;
        }
        if !spec.fields.is_empty() {
            check_url_defaults(&spec.fields, &at)?;
        }
    }
    Ok(())
}

pub(super) fn check_strict_urls(
    specs: &[FieldSpec],
    values: &BTreeMap<String, Value>,
    base: &str,
) -> Result<()> {
    for (k, v) in values {
        if let Some(spec) = specs.iter().find(|s| !s.is_ui_only() && &s.key == k) {
            validate_url_or_link_spec_strict(spec, v).map_err(|_| bad(&format!("{base}.{k}")))?;
        }
    }
    Ok(())
}

fn reject_null_value(v: &Value, path: &str) -> Result<()> {
    match v {
        Value::Null => Err(bad(path)),
        Value::Array(arr) => {
            for (i, item) in arr.iter().enumerate() {
                reject_null_value(item, &format!("{path}[{i}]"))?;
            }
            Ok(())
        }
        Value::Object(map) => {
            for (k, val) in map {
                reject_null_value(val, &format!("{path}.{k}"))?;
            }
            Ok(())
        }
        _ => Ok(()),
    }
}
