//! Map only schema-declared positions. Freeze all targets before saving the first one.
use super::{
    demo::{Result, Tx, bad},
    demo_fields::{Keys, check_value},
    *,
};
use crate::storage::{overrides as studio, theme::ActiveTheme};
use opendash_core::{
    blueprint::references::LogicalKey,
    builder::BuilderDocument,
    field_schema::{FieldType, SelectOptionsSource},
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Layout {
    key: String,
    region_key: Value,
    document: BuilderDocument,
}
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Layouts {
    layout_version: u8,
    targets: Vec<Layout>,
}
pub(super) struct Plan {
    pub data: Layouts,
    pub fences: Vec<String>,
    baselines: Vec<studio::TemplateDocumentResponse>,
}
impl Plan {
    pub fn summary(&self) -> Value {
        Value::Array(self.data.targets.iter().map(|t|json!({"key":t.key,"region_key":t.region_key,"roots":t.document.blocks.len()})).collect())
    }
    pub fn len(&self) -> usize {
        self.data.targets.len()
    }
    pub fn empty(&self) -> bool {
        self.data.targets.is_empty()
    }
    pub async fn prepare(
        tx: &mut Tx<'_>,
        root: &Path,
        active: &ActiveTheme,
        keys: &Keys,
        media: &media::IngestedBlueprintMedia,
        export: Option<&[String]>,
        file: Option<Value>,
    ) -> Result<Self> {
        let data = match file {
            Some(v) => {
                let input: Layouts = serde_json::from_value(v).map_err(|_| bad("layouts.json"))?;
                if input.layout_version != 1 || input.targets.is_empty() {
                    return Err(bad("layout_version"));
                }
                input
            }
            None => Layouts {
                layout_version: 1,
                targets: vec![],
            },
        };
        let names = export.map(|v| v.to_vec()).unwrap_or_else(|| {
            data.targets
                .iter()
                .map(|t| t.key.clone())
                .collect::<Vec<_>>()
        });
        if names.len() > 64 || names.iter().collect::<BTreeSet<_>>().len() != names.len() {
            return Err(bad("targets"));
        }
        let mut out = Self {
            data,
            baselines: vec![],
            fences: vec![],
        };
        if names.is_empty() {
            return Ok(out);
        }
        let catalog = builder_preflight::catalog(tx, None).await?;
        let map = if export.is_some() {
            Bindings::load(tx, keys, media).await?
        } else {
            Bindings::default()
        };
        for (i, name) in names.iter().enumerate() {
            let path = format!("targets[{i}]");
            let snap = studio::demo_baseline(tx, root, active, name, export.is_some())
                .await
                .map_err(|_| bad(&format!("{path}.key")))?;
            if export.is_some() {
                let doc = snap.document.as_ref().ok_or_else(|| bad(&path))?;
                studio::demo_validate(tx, active, &snap, doc)
                    .await
                    .map_err(|_| bad(&format!("{path}.document")))?;
                let document = map.rewrite(keys, &catalog, doc, &path, true)?;
                out.data.targets.push(Layout {
                    key: name.clone(),
                    region_key: json!(snap.region_key),
                    document,
                });
            } else {
                let item = &out.data.targets[i];
                if item.region_key != json!(snap.region_key) {
                    return Err(bad(&format!("{path}.region_key")));
                }
                keys.blocks(
                    &mut json!(item.document.blocks),
                    &catalog,
                    &format!("{path}.document.blocks"),
                    &mut check_value,
                )?;
                out.fences.push(
                    studio::demo_candidate(tx, active, &snap, &item.document)
                        .await
                        .map_err(|_| bad(&path))?,
                );
            }
            out.baselines.push(snap);
        }
        Ok(out)
    }
    pub async fn save(
        &self,
        tx: &mut Tx<'_>,
        root: &Path,
        active: &ActiveTheme,
        keys: &Keys,
        media: &media::IngestedBlueprintMedia,
    ) -> Result<()> {
        if self.empty() {
            return Ok(());
        }
        let map = Bindings::load(tx, keys, media).await?;
        let catalog = builder_preflight::catalog(tx, None).await?;
        let mut docs = vec![];
        for (i, item) in self.data.targets.iter().enumerate() {
            let at = format!("targets[{i}]");
            let now = studio::demo_baseline(tx, root, active, &item.key, false)
                .await
                .map_err(|_| bad(&at))?;
            if studio::demo_candidate(tx, active, &now, &item.document)
                .await
                .map_err(|_| bad(&at))?
                != self.fences[i]
            {
                return Err(BlueprintApplyError::Conflict("demo_preview_stale".into()));
            }
            docs.push(map.rewrite(keys, &catalog, &item.document, &at, false)?);
        }
        // All candidates are checked against the same baseline. Native writes here are uncommitted.
        for (i, (snap, doc)) in self.baselines.iter().zip(&docs).enumerate() {
            studio::save_typed_override_with_prior_in_tx(
                tx,
                &snap.target,
                doc,
                None,
                snap.document.as_ref(),
                false,
            )
            .await
            .map_err(|_| bad(&format!("targets[{i}].document")))?;
        }
        // Check roles and cycles on the whole projected graph including all changed parts.
        for (i, (snap, doc)) in self.baselines.iter().zip(&docs).enumerate() {
            let at = format!("targets[{i}]");
            studio::demo_validate(tx, active, snap, doc)
                .await
                .map_err(|_| bad(&at))?;
            let reopened = studio::template_document_in_tx(tx, root, &snap.target)
                .await
                .map_err(|_| bad(&at))?;
            let doc = reopened.document.as_ref().ok_or_else(|| bad(&at))?;
            let logical = map.rewrite(keys, &catalog, doc, &at, true)?;
            let expected = map.rewrite(keys, &catalog, &docs[i], &at, true)?;
            if logical != expected {
                return Err(bad(&at));
            }
        }
        Ok(())
    }
}
#[derive(Default)]
struct Bindings {
    native: BTreeMap<String, Value>,
    reverse: BTreeMap<(String, String), String>,
}
impl Bindings {
    async fn load(
        tx: &mut Tx<'_>,
        keys: &Keys,
        media: &media::IngestedBlueprintMedia,
    ) -> Result<Self> {
        let mut map = Self::default();
        for key in &keys.keys {
            let Some(v) = references::lookup(tx, key, None).await? else {
                continue;
            };
            let token = match key {
                LogicalKey::Entry(t, _, s) if t == "product" => format!("$product:{s}"),
                LogicalKey::Entry(t, _, s) => format!("$entry:{t}:{s}"),
                LogicalKey::Term(t, _, s) => format!("$term:{t}:{s}"),
                LogicalKey::Menu(m) => format!("$menu:{m}"),
            };
            map.native.insert(token, v);
        }
        for (slug, id) in forms::load_existing_form_ids_in_conn(tx).await? {
            if keys.forms.contains(&slug) {
                map.native
                    .insert(format!("$form:{slug}"), json!(id.to_string()));
            }
        }
        for (k, id) in &media.media_map {
            if !media.planned_images.contains(id) {
                map.native.insert(format!("$media:{k}"), json!(id));
            }
        }
        for (token, v) in &map.native {
            let kind = match token.split(':').next().unwrap_or_default() {
                "$product" => "$entry",
                s => s,
            };
            map.reverse
                .entry((kind.to_string(), v.to_string()))
                .or_insert_with(|| token.clone());
        }
        Ok(map)
    }
    fn rewrite(
        &self,
        keys: &Keys,
        catalog: &builder_preflight::Catalog,
        doc: &BuilderDocument,
        base: &str,
        export: bool,
    ) -> Result<BuilderDocument> {
        let mut blocks = json!(doc.blocks);
        keys.blocks(
            &mut blocks,
            catalog,
            &format!("{base}.document.blocks"),
            &mut |keys, spec, parent, v, path| {
                if export {
                    let kind = match (spec.field_type, spec.options_source) {
                        (FieldType::Media | FieldType::Gallery, _) => "$media",
                        (FieldType::EntryRef, _) => "$entry",
                        (FieldType::TermRef, _) => "$term",
                        (_, Some(SelectOptionsSource::Menus)) => "$menu",
                        (_, Some(SelectOptionsSource::ContactForms)) => "$form",
                        _ => return Err(bad(path)),
                    };
                    let token = self
                        .reverse
                        .get(&(kind.into(), v.to_string()))
                        .ok_or_else(|| bad(path))?;
                    *v = json!(token);
                }
                check_value(keys, spec, parent, v, path)?;
                if !export {
                    let raw = v.as_str().ok_or_else(|| bad(path))?;
                    let token = raw
                        .strip_prefix("$entry:product:")
                        .map(|s| format!("$product:{s}"))
                        .unwrap_or_else(|| raw.into());
                    *v = self.native.get(&token).ok_or_else(|| bad(path))?.clone();
                }
                Ok(())
            },
        )?;
        let bytes =
            serde_json::to_vec(&json!({"schema_version":doc.schema_version,"blocks":blocks}))
                .map_err(|_| bad(base))?;
        BuilderDocument::from_json(&bytes).map_err(|_| bad(base))
    }
}
