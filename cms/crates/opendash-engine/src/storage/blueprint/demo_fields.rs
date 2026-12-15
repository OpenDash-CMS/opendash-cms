//! Demo inputs are closed over explicitly declared content and Commerce terms.
use super::{
    demo::{Result, Tx, bad},
    *,
};
use opendash_core::{
    blueprint::{
        BlueprintMenuItemSpec,
        references::{LogicalKey, parse_reference},
    },
    field_schema::{FieldSpec, FieldType, SelectOptionsSource},
};
use std::collections::BTreeSet;

pub(super) struct Keys {
    pub keys: BTreeSet<LogicalKey>,
    pub forms: BTreeSet<String>,
    pub media: BTreeSet<String>,
    pub locale: String,
}
impl Keys {
    pub fn new(bp: &SiteBlueprintV1, locale: &str) -> Result<Self> {
        let mut keys = BTreeSet::new();
        for e in bp.entries.iter().chain(&references::products(bp)) {
            if e.locale.as_deref().is_some_and(|l| l != locale) {
                return Err(bad("entries.locale"));
            }
            keys.insert(LogicalKey::Entry(
                e.content_type.clone(),
                locale.into(),
                e.slug.clone(),
            ));
        }
        for t in &bp.terms {
            if t.locale.as_deref().is_some_and(|l| l != locale) {
                return Err(bad("terms.locale"));
            }
            keys.insert(LogicalKey::Term(
                t.taxonomy.clone(),
                locale.into(),
                t.slug.clone(),
            ));
        }
        for (t, l, s) in references::implicit(bp, locale) {
            keys.insert(LogicalKey::Term(t, l, s));
        }
        for m in &bp.menus {
            keys.insert(LogicalKey::Menu(m.key.clone()));
        }
        let out = Self {
            keys,
            forms: bp.contact_forms.iter().map(|f| f.slug.clone()).collect(),
            media: bp.media.iter().map(|m| m.key.clone()).collect(),
            locale: locale.into(),
        };
        for (i, m) in bp.menus.iter().enumerate() {
            out.menu(&m.items, &format!("menus[{i}].items"))?;
        }
        Ok(out)
    }
    fn menu(&self, items: &[BlueprintMenuItemSpec], base: &str) -> Result<()> {
        for (i, m) in items.iter().enumerate() {
            let at = format!("{base}[{i}]");
            if m.locale.as_ref().is_some_and(|l| l != &self.locale) {
                return Err(bad(&at));
            }
            if let Some(s) = &m.entry_slug {
                let mut candidates=self.keys.iter().filter(|k|matches!(k,LogicalKey::Entry(t,_,slug) if s==slug&&m.content_type.as_ref().is_none_or(|ty|ty==t)));
                if candidates.next().is_none() || candidates.next().is_some() {
                    return Err(bad(&at));
                }
            }
            if let Some(s) = &m.term_slug
                && !self.keys.contains(&LogicalKey::Term(
                    m.taxonomy.clone().unwrap_or_default(),
                    self.locale.clone(),
                    s.clone(),
                ))
            {
                return Err(bad(&at));
            }
            self.menu(&m.children, &format!("{at}.children"))?;
        }
        Ok(())
    }
    pub async fn check(&self, tx: &mut Tx<'_>, bp: &SiteBlueprintV1) -> Result<()> {
        let catalog = builder_preflight::catalog(tx, None).await?;
        let mut specs = BTreeMap::new();
        for (i, e) in bp
            .entries
            .iter()
            .chain(&references::products(bp))
            .enumerate()
        {
            let path = if i < bp.entries.len() {
                format!("entries[{i}]")
            } else {
                format!("commerce.products[{}]", i - bp.entries.len())
            };
            if !specs.contains_key(&e.content_type) {
                let schema = crate::storage::content::load_effective_content_schema_in_tx(
                    tx,
                    &e.content_type,
                )
                .await
                .map_err(|_| bad(&path))?
                .ok_or_else(|| bad(&path))?;
                specs.insert(
                    e.content_type.clone(),
                    schema
                        .effective_fields
                        .into_values()
                        .map(|f| f.definition)
                        .collect::<Vec<_>>(),
                );
            }
            if let Some(values) = &e.fields {
                let mut fields = json!(values);
                self.fields(
                    &mut fields,
                    &specs[&e.content_type],
                    &format!("{path}.fields"),
                    false,
                    &mut check_value,
                )?;
            }
            if let Some(list) = &e.builder_blocks {
                self.blocks(
                    &mut json!(list),
                    &catalog,
                    &format!("{path}.builder_blocks"),
                    &mut check_value,
                )?;
            }
        }
        if let Some(opts) = bp.theme.as_ref().and_then(|t| t.options.as_ref()) {
            self.fields(
                &mut json!(opts),
                &builder_preflight::option_specs(tx, None).await?,
                "theme.options",
                true,
                &mut check_value,
            )?;
        }
        Ok(())
    }
    pub fn blocks(
        &self,
        list: &mut Value,
        catalog: &builder_preflight::Catalog,
        base: &str,
        visit: &mut Visitor<'_>,
    ) -> Result<()> {
        for (i, b) in list.as_array_mut().into_iter().flatten().enumerate() {
            let path = format!("{base}[{i}]");
            let id = b["block_id"].as_str().ok_or_else(|| bad(&path))?;
            let reg = catalog.get(id).ok_or_else(|| bad(&path))?;
            if let Some(props) = b.get_mut("props") {
                self.fields(
                    props,
                    &reg.descriptor.schema.fields,
                    &format!("{path}.props"),
                    false,
                    visit,
                )?;
            }
            if let Some(children) = b.get_mut("children") {
                self.blocks(children, catalog, &format!("{path}.children"), visit)?;
            }
        }
        Ok(())
    }
    fn fields(
        &self,
        values: &mut Value,
        specs: &[FieldSpec],
        base: &str,
        options: bool,
        visit: &mut Visitor<'_>,
    ) -> Result<()> {
        let parent = values.clone();
        for (k, v) in values.as_object_mut().ok_or_else(|| bad(base))? {
            let path = format!("{base}.{k}");
            let Some(spec) = specs.iter().find(|s| &s.key == k) else {
                // Built-in editor columns are not always present in the custom field registry.
                if base.ends_with(".fields")
                    && matches!(k.as_str(), "body" | "excerpt")
                    && v.is_string()
                {
                    continue;
                }
                if base.ends_with(".fields")
                    && k == "featured_image"
                    && v.as_str()
                        .and_then(|s| s.strip_prefix("$media:"))
                        .is_some_and(|s| self.media.contains(s))
                {
                    continue;
                }
                return Err(bad(base));
            };
            if spec.is_withdrawn()
                || spec.field_type == FieldType::Secret
                || (options && (!spec.public || spec.translatable))
            {
                return Err(bad(&path));
            }
            if v.is_null() {
                continue;
            }
            if spec.field_type == FieldType::Group {
                self.fields(v, &spec.fields, &path, options, visit)?;
                continue;
            }
            if let Value::Array(items) = v {
                let mut used = BTreeSet::new();
                for (j, value) in items.iter_mut().enumerate() {
                    let at = format!("{path}[{j}]");
                    if spec.field_type == FieldType::Repeater {
                        self.fields(value, &spec.fields, &at, options, visit)?;
                    } else if typed(spec) {
                        visit(self, spec, &parent, value, &at)?;
                        if !used.insert(value.to_string()) {
                            return Err(bad(&at));
                        }
                    }
                }
            } else if typed(spec) && v.as_str() != Some("") {
                visit(self, spec, &parent, v, &path)?;
            } else if matches!(spec.options_source, Some(SelectOptionsSource::Patterns))
                || v.as_str()
                    .is_some_and(|s| s.starts_with("$media:") || s.starts_with("$form:"))
            {
                return Err(bad(&path));
            }
        }
        Ok(())
    }
}
type Visitor<'a> = dyn FnMut(&Keys, &FieldSpec, &Value, &mut Value, &str) -> Result<()> + 'a;
fn typed(s: &FieldSpec) -> bool {
    matches!(
        s.field_type,
        FieldType::EntryRef | FieldType::TermRef | FieldType::Media | FieldType::Gallery
    ) || matches!(
        s.options_source,
        Some(SelectOptionsSource::ContactForms | SelectOptionsSource::Menus)
    )
}
pub(super) fn check_value(
    keys: &Keys,
    spec: &FieldSpec,
    parent: &Value,
    value: &mut Value,
    path: &str,
) -> Result<()> {
    let s = value.as_str().ok_or_else(|| bad(path))?;
    let valid = if matches!(spec.field_type, FieldType::Media | FieldType::Gallery) {
        s.strip_prefix("$media:")
            .is_some_and(|k| keys.media.contains(k))
    } else if spec.options_source == Some(SelectOptionsSource::ContactForms) {
        s.strip_prefix("$form:")
            .is_some_and(|k| keys.forms.contains(k))
    } else {
        parse_reference(s, spec, &keys.locale, parent)
            .map_err(|_| bad(path))?
            .is_some_and(|k| keys.keys.contains(&k))
    };
    if !valid {
        return Err(bad(path));
    }
    Ok(())
}

pub(super) fn rewrite_term_media_values(
    values: &mut BTreeMap<String, Value>,
    specs: &[FieldSpec],
    media_map: &BTreeMap<String, String>,
    reverse_keys: &BTreeMap<String, String>,
    export: bool,
    base: &str,
) -> Result<()> {
    for (k, v) in values.iter_mut() {
        let path = format!("{base}.{k}");
        let Some(spec) = specs.iter().find(|s| !s.is_ui_only() && &s.key == k) else {
            return Err(bad(&path));
        };
        rewrite_term_field_value(spec, v, media_map, reverse_keys, export, &path)?;
    }
    Ok(())
}

fn rewrite_term_field_value(
    spec: &FieldSpec,
    val: &mut Value,
    media_map: &BTreeMap<String, String>,
    reverse_keys: &BTreeMap<String, String>,
    export: bool,
    path: &str,
) -> Result<()> {
    match spec.field_type {
        FieldType::Media => {
            let s = val.as_str().ok_or_else(|| bad(path))?;
            if s.is_empty() {
                return Ok(());
            }
            if export {
                let key = reverse_keys.get(s).ok_or_else(|| bad(path))?;
                *val = json!(format!("$media:{key}"));
            } else {
                let key = s.strip_prefix("$media:").ok_or_else(|| bad(path))?;
                let id = media_map.get(key).ok_or_else(|| bad(path))?;
                *val = json!(id);
            }
        }
        FieldType::Gallery => {
            let arr = val.as_array_mut().ok_or_else(|| bad(path))?;
            let mut seen = BTreeSet::new();
            for (i, item) in arr.iter_mut().enumerate() {
                let at = format!("{path}[{i}]");
                let s = item.as_str().ok_or_else(|| bad(&at))?;
                if export {
                    if !seen.insert(s.to_owned()) {
                        return Err(bad(&at));
                    }
                    let key = reverse_keys.get(s).ok_or_else(|| bad(&at))?;
                    *item = json!(format!("$media:{key}"));
                } else {
                    let key = s.strip_prefix("$media:").ok_or_else(|| bad(&at))?;
                    let id = media_map.get(key).ok_or_else(|| bad(&at))?;
                    if !seen.insert(id.clone()) {
                        return Err(bad(&at));
                    }
                    *item = json!(id);
                }
            }
        }
        FieldType::Group => {
            let obj = val.as_object_mut().ok_or_else(|| bad(path))?;
            for (k, child) in obj.iter_mut() {
                let at = format!("{path}.{k}");
                let Some(sub) = spec.fields.iter().find(|s| !s.is_ui_only() && &s.key == k) else {
                    return Err(bad(&at));
                };
                rewrite_term_field_value(sub, child, media_map, reverse_keys, export, &at)?;
            }
        }
        FieldType::Repeater => {
            let arr = val.as_array_mut().ok_or_else(|| bad(path))?;
            for (i, row) in arr.iter_mut().enumerate() {
                let row_path = format!("{path}[{i}]");
                let obj = row.as_object_mut().ok_or_else(|| bad(&row_path))?;
                for (k, child) in obj.iter_mut() {
                    let at = format!("{row_path}.{k}");
                    let Some(sub) = spec.fields.iter().find(|s| !s.is_ui_only() && &s.key == k)
                    else {
                        return Err(bad(&at));
                    };
                    rewrite_term_field_value(sub, child, media_map, reverse_keys, export, &at)?;
                }
            }
        }
        _ => {}
    }
    Ok(())
}
