//! Resolve only declared fields. The plan retains input positions even when writes move.
use super::*;
use opendash_core::{
    blueprint::{
        BlueprintEntrySpec,
        references::{LogicalKey as Key, parse_reference},
    },
    builder::canonical_legacy_block_id,
    field_schema::{FieldSpec, FieldType},
};
use sqlx::SqliteConnection;
use std::collections::BTreeSet;

type Result<T> = std::result::Result<T, BlueprintApplyError>;
pub(super) fn invalid(path: &str, reason: &str) -> BlueprintApplyError {
    BlueprintApplyError::Validation(vec![BlueprintFieldError {
        path: path.into(),
        message: reason.into(),
    }])
}

pub(super) fn products(bp: &SiteBlueprintV1) -> Vec<BlueprintEntrySpec> {
    bp.commerce
        .iter()
        .flat_map(|c| &c.products)
        .map(|p| BlueprintEntrySpec {
            content_type: "product".into(),
            slug: p.slug.clone(),
            locale: p.locale.clone(),
            title: p.title.clone(),
            status: p.status.clone(),
            fields: p.fields.clone(),
            builder_blocks: p.builder_blocks.clone(),
            excerpt: p.excerpt.clone(),
            page_layout_key: None,
            terms: vec![],
        })
        .collect()
}
pub(super) fn implicit(bp: &SiteBlueprintV1, default: &str) -> BTreeSet<(String, String, String)> {
    let mut out = BTreeSet::new();
    for p in bp.commerce.iter().flat_map(|c| &c.products) {
        for (kind, slugs) in [("product_cat", &p.categories), ("product_tag", &p.tags)] {
            for slug in slugs.iter().map(|s| s.trim()).filter(|s| !s.is_empty()) {
                out.insert((
                    kind.into(),
                    p.locale.as_deref().unwrap_or(default).into(),
                    slug.into(),
                ));
            }
        }
    }
    out
}
#[derive(Debug)]
struct Patch {
    path: String,
    pointer: String,
    key: Key,
}
#[derive(Default, Debug)]
struct Node {
    root: String,
    patches: Vec<Patch>,
}
impl Node {
    fn fields(
        &mut self,
        obj: &Value,
        specs: &[FieldSpec],
        locale: &str,
        base: &str,
        ptr: &str,
    ) -> Result<()> {
        for spec in specs {
            let Some(v) = obj.get(&spec.key) else {
                continue;
            };
            let path = format!("{base}.{}", spec.key);
            let pointer = format!("{ptr}/{}", spec.key.replace('~', "~0").replace('/', "~1"));
            if spec.field_type == FieldType::Group {
                self.fields(v, &spec.fields, locale, &path, &pointer)?;
                continue;
            }
            let arr = v.as_array();
            for (i, value) in arr
                .map(Vec::as_slice)
                .unwrap_or(std::slice::from_ref(v))
                .iter()
                .enumerate()
            {
                let (at, slot) = if arr.is_some() {
                    (format!("{path}[{i}]"), format!("{pointer}/{i}"))
                } else {
                    (path.clone(), pointer.clone())
                };
                if spec.field_type == FieldType::Repeater {
                    self.fields(value, &spec.fields, locale, &at, &slot)?;
                } else if let Some(s) = value.as_str()
                    && let Some(key) =
                        parse_reference(s, spec, locale, obj).map_err(|m| invalid(&at, m))?
                {
                    if arr.is_some_and(|a| spec.max_items.is_some_and(|m| a.len() > m))
                        || arr.is_some() != spec.multiple
                        || spec.is_withdrawn()
                        || spec.max_items.is_some_and(|max| i >= max)
                    {
                        return Err(invalid(
                            &at,
                            "Reference does not match field cardinality or availability",
                        ));
                    }
                    self.patches.push(Patch {
                        path: at,
                        pointer: slot,
                        key,
                    });
                }
            }
        }
        Ok(())
    }
    fn blocks(
        &mut self,
        blocks: &Value,
        catalog: &builder_preflight::Catalog,
        locale: &str,
        base: &str,
        ptr: &str,
    ) -> Result<()> {
        for (i, b) in blocks.as_array().into_iter().flatten().enumerate() {
            let path = format!("{base}[{i}]");
            let p = format!("{ptr}/{i}");
            if let Some(id) = b["block_id"].as_str()
                && let Some(reg) = catalog.get(canonical_legacy_block_id(id))
            {
                let mut props = b["props"].clone();
                let alias = canonical_legacy_block_id(id) == "core/list"
                    && props.get("include_ids").is_none()
                    && props.get("entry_ids").is_some();
                let start = self.patches.len();
                if alias {
                    props["include_ids"] = props["entry_ids"].clone();
                }
                self.fields(
                    &props,
                    &reg.descriptor.schema.fields,
                    locale,
                    &format!("{path}.props"),
                    &format!("{p}/props"),
                )?;
                if alias {
                    for patch in &mut self.patches[start..] {
                        patch.pointer = patch.pointer.replace("/include_ids/", "/entry_ids/");
                        patch.path = patch.path.replace(".include_ids[", ".entry_ids[");
                    }
                }
            }
            self.blocks(
                &b["children"],
                catalog,
                locale,
                &format!("{path}.children"),
                &format!("{p}/children"),
            )?;
        }
        Ok(())
    }
    fn fill(&self, obj: &mut Value, values: &BTreeMap<Key, Value>) -> Result<()> {
        for patch in &self.patches {
            let value = values
                .get(&patch.key)
                .ok_or_else(|| invalid(&patch.path, "Target was not created"))?;
            *obj.pointer_mut(&patch.pointer)
                .ok_or_else(|| invalid(&patch.path, "Reference position changed"))? = value.clone();
        }
        for patch in &self.patches {
            if let Some((parent, index)) = patch.pointer.rsplit_once('/')
                && let Some(arr) = obj.pointer(parent).and_then(Value::as_array)
                && let Ok(i) = index.parse::<usize>()
                && let Some(j) = arr
                    .iter()
                    .enumerate()
                    .find_map(|(j, v)| (i != j && v == &arr[i]).then_some(j))
            {
                let field = patch
                    .path
                    .rsplit_once('[')
                    .map_or(patch.path.as_str(), |(base, _)| base);
                return Err(invalid(
                    &format!("{field}[{}]", i.max(j)),
                    "Duplicate reference after resolution",
                ));
            }
        }
        Ok(())
    }
}

pub(super) struct Plan {
    nodes: Vec<Node>,
    options: Node,
    keys: Vec<Key>,
    pub order: Vec<usize>,
    values: BTreeMap<Key, Value>,
    provisional: BTreeSet<Key>,
}
fn encode(v: &impl serde::Serialize) -> Value {
    serde_json::to_value(v).expect("typed blueprint JSON")
}
fn decode<T: serde::de::DeserializeOwned>(v: Value, path: &str) -> Result<T> {
    serde_json::from_value(v).map_err(|_| invalid(path, "Invalid resolved reference"))
}
pub(super) type Bindings = BTreeMap<String, (Key, Option<Value>)>;
impl Plan {
    pub fn bindings(&self) -> Bindings {
        self.nodes
            .iter()
            .chain([&self.options])
            .flat_map(|n| &n.patches)
            .map(|p| {
                let value = &self.values[&p.key];
                let expected = if self.provisional.contains(&p.key) {
                    None
                } else {
                    Some(value.clone())
                };
                (p.path.clone(), (p.key.clone(), expected))
            })
            .collect()
    }
    pub fn check(&self, expected: &Bindings) -> Result<()> {
        let current = self.bindings();
        if expected.len() != current.len()
            || expected.iter().any(|(path, (key, id))| {
                current
                    .get(path)
                    .is_none_or(|(k, v)| k != key || (id.is_some() && id != v))
            })
        {
            return Err(BlueprintApplyError::Conflict(
                "Reference or schema changed during import".into(),
            ));
        }
        Ok(())
    }

    pub fn entry(&self, index: usize, entry: &BlueprintEntrySpec) -> Result<BlueprintEntrySpec> {
        if self.nodes[index].patches.is_empty() {
            return Ok(entry.clone());
        }
        let mut obj = encode(entry);
        self.nodes[index].fill(&mut obj, &self.values)?;
        decode(obj, &self.nodes[index].root)
    }
    pub fn resolve_options(&self, bp: &mut SiteBlueprintV1) -> Result<()> {
        if let Some(opts) = bp.theme.as_mut().and_then(|t| t.options.as_mut()) {
            let mut obj = encode(opts);
            self.options.fill(&mut obj, &self.values)?;
            *opts = decode(obj, "theme.options")?;
        }
        Ok(())
    }
    pub async fn written(&mut self, conn: &mut SqliteConnection, index: usize) -> Result<()> {
        let key = &self.keys[index];
        if self.values.contains_key(key) {
            let value = lookup(conn, key, None)
                .await?
                .ok_or_else(|| invalid(&self.nodes[index].root, "Inactive target after write"))?;
            self.provisional.remove(key);
            self.values.insert(key.clone(), value);
        }
        Ok(())
    }
    pub fn ensure_ready(&self, idx: Option<usize>) -> Result<()> {
        let n = idx.map(|i| &self.nodes[i]).unwrap_or(&self.options);
        if let Some(p) = n.patches.iter().find(|p| self.provisional.contains(&p.key)) {
            return Err(invalid(&p.path, "Dependency was not written"));
        }
        Ok(())
    }
    pub fn has_refs(&self) -> bool {
        !self.values.is_empty()
    }
    pub fn path(&self, i: usize) -> &str {
        &self.nodes[i].root
    }
}

pub(super) async fn lookup(
    conn: &mut SqliteConnection,
    key: &Key,
    locale_plan: Option<&preflight::PreflightLocalePlan>,
) -> Result<Option<Value>> {
    let db_loc = |loc: &String| {
        locale_plan.map_or(loc.clone(), |plan| {
            preflight::db_lookup_locale(plan, loc).to_owned()
        })
    };
    let value=match key{
        Key::Entry(ty,l,slug)=>sqlx::query_scalar::<_,i64>("SELECT e.id FROM content_entries e JOIN content_types t ON t.key=e.content_type_key JOIN site_locales sl ON sl.code=e.locale WHERE e.content_type_key=? AND e.locale=? AND e.slug=? AND e.trashed_at IS NULL AND t.provider_status='active' AND t.declaration_state='declared' AND sl.enabled=1 AND sl.deleted_at IS NULL")
          .bind(ty).bind(db_loc(l)).bind(slug).fetch_optional(&mut *conn).await?.map(Value::from),
        Key::Term(t,l,slug)=>sqlx::query_scalar::<_,i64>("SELECT x.id FROM taxonomy_terms x JOIN taxonomy_definitions d ON d.key=x.kind JOIN site_locales sl ON sl.code=x.locale WHERE x.kind=? AND x.locale=? AND x.slug=? AND d.provider_status='active' AND d.declaration_state='declared' AND sl.enabled=1 AND sl.deleted_at IS NULL")
          .bind(t).bind(db_loc(l)).bind(slug).fetch_optional(&mut *conn).await?.map(Value::from),
        Key::Menu(k)=>sqlx::query_scalar::<_,String>("SELECT menu_key FROM site_menus WHERE menu_key=?").bind(k).fetch_optional(&mut *conn).await?.map(Value::from)
    };
    Ok(value)
}

pub(super) async fn plan(
    conn: &mut SqliteConnection,
    bp: &SiteBlueprintV1,
    default: &str,
    locale_plan: Option<&preflight::PreflightLocalePlan>,
    candidate: Option<&builder_preflight::Candidate>,
) -> Result<Plan> {
    let all_products = products(bp);
    let mut nodes = vec![];
    let mut keys = vec![];
    let mut producers = BTreeMap::new();
    let mut declared = BTreeSet::new();
    for (i, t) in bp.terms.iter().enumerate() {
        if !declared.insert(Key::Term(
            t.taxonomy.clone(),
            t.locale.as_deref().unwrap_or(default).into(),
            t.slug.clone(),
        )) {
            return Err(invalid(
                &format!("terms[{i}]"),
                "Duplicate term declaration",
            ));
        }
    }
    declared.extend(
        implicit(bp, default)
            .into_iter()
            .map(|(t, l, s)| Key::Term(t, l, s)),
    );
    for (i, m) in bp.menus.iter().enumerate() {
        if !declared.insert(Key::Menu(m.key.clone())) {
            return Err(invalid(
                &format!("menus[{i}]"),
                "Duplicate menu declaration",
            ));
        }
    }
    let catalog = builder_preflight::catalog(conn, candidate).await?;
    let mut fields = BTreeMap::new();
    for (i, e) in bp.entries.iter().chain(&all_products).enumerate() {
        let root = if i < bp.entries.len() {
            format!("entries[{i}]")
        } else {
            format!("commerce.products[{}]", i - bp.entries.len())
        };
        let mut node = Node {
            root: root.clone(),
            ..Default::default()
        };
        let locale = e.locale.as_deref().unwrap_or(default);
        let key = Key::Entry(e.content_type.clone(), locale.into(), e.slug.clone());
        if producers.insert(key.clone(), i).is_some() {
            return Err(invalid(&root, "Duplicate content declaration"));
        }
        keys.push(key);
        if let Some(values) = &e.fields {
            if !fields.contains_key(&e.content_type) {
                let schema = crate::storage::content::load_effective_content_schema_in_tx(
                    conn,
                    &e.content_type,
                )
                .await
                .map_err(|_| invalid(&root, "Cannot read field schema"))?;
                let mut specs: Vec<_> = schema
                    .into_iter()
                    .flat_map(|s| s.effective_fields.into_values().map(|f| f.definition))
                    .collect();
                if locale_plan.is_some() {
                    for g in &bp.field_groups {
                        if let Some(raw) = &g.location_rules
                            && let Ok(rules) = serde_json::from_value::<
                                opendash_core::content::LocationRuleGroups,
                            >(raw.clone())
                            && let Ok(targets) =
                                opendash_core::content::extract_materialized_targets(&rules)
                            && targets.iter().any(|(kind, target)| {
                                kind == "content_type" && target == &e.content_type
                            })
                        {
                            for f in &g.fields {
                                if let Ok(field) = serde_json::from_value::<FieldSpec>(f.clone()) {
                                    specs.retain(|s| s.key != field.key);
                                    specs.push(field)
                                }
                            }
                        }
                    }
                }
                fields.insert(e.content_type.clone(), specs);
            }
            node.fields(
                &encode(values),
                &fields[&e.content_type],
                locale,
                &format!("{root}.fields"),
                "/fields",
            )?;
        }
        if let Some(blocks) = &e.builder_blocks {
            node.blocks(
                &encode(blocks),
                &catalog,
                locale,
                &format!("{root}.builder_blocks"),
                "/builder_blocks",
            )?;
        }
        nodes.push(node);
    }
    let mut options = Node::default();
    if let Some(opts) = bp.theme.as_ref().and_then(|t| t.options.as_ref()) {
        options.fields(
            &encode(opts),
            &builder_preflight::option_specs(conn, candidate).await?,
            default,
            "theme.options",
            "",
        )?;
    }
    let mut values = BTreeMap::new();
    let mut provisional = BTreeSet::new();
    let mut edges = vec![BTreeSet::new(); nodes.len()];
    let mut waiting = vec![0; nodes.len()];
    for (i, node) in nodes.iter().chain([&options]).enumerate() {
        for p in &node.patches {
            let producer = producers.get(&p.key);
            if matches!(&p.key, Key::Entry(t,_,_) if t=="product")
                && bp.commerce.as_ref().and_then(|c| c.enabled) == Some(false)
            {
                return Err(invalid(&p.path, "Commerce is disabled"));
            }
            if let Some(&from) = producer
                && i < nodes.len()
                && edges[from].insert(i)
            {
                waiting[i] += 1
            }
            if values.contains_key(&p.key) {
                continue;
            }
            if values.len() >= 4096 {
                return Err(invalid(&p.path, "Reference budget exceeded"));
            }
            let found = lookup(conn, &p.key, locale_plan).await?;
            // Only validation copies may contain stand-in IDs. Every dependency is
            // reloaded after the producer writes, before a consumer is materialized.
            let value = match found {
                Some(v) => v,
                None if producer.is_some()
                    || (locale_plan.is_some() && declared.contains(&p.key)) =>
                {
                    provisional.insert(p.key.clone());
                    match &p.key {
                        Key::Menu(k) => json!(k),
                        _ => json!(9_000_000_000_000_000_i64 - values.len() as i64),
                    }
                }
                None => return Err(invalid(&p.path, "Unknown or unavailable reference")),
            };
            values.insert(p.key.clone(), value);
        }
    }
    let mut ready: BTreeSet<_> = (0..nodes.len()).filter(|i| waiting[*i] == 0).collect();
    let mut order = vec![];
    while let Some(i) = ready.pop_first() {
        order.push(i);
        for &target in &edges[i] {
            waiting[target] -= 1;
            if waiting[target] == 0 {
                ready.insert(target);
            }
        }
    }
    if order.len() != nodes.len() {
        for (i, n) in nodes.iter().enumerate() {
            if waiting[i] > 0
                && let Some(p) = n
                    .patches
                    .iter()
                    .find(|p| producers.get(&p.key).is_some_and(|idx| waiting[*idx] > 0))
            {
                let mut err = opendash_core::builder::BuilderDiagnostic::new(
                    "builder.invalid_reference",
                    &p.path,
                    "Circular content reference",
                );
                err.related_path = Some(nodes[producers[&p.key]].root.clone());
                return Err(BlueprintApplyError::Builder(vec![err], false));
            }
        }
    }
    Ok(Plan {
        nodes,
        keys,
        values,
        provisional,
        options,
        order,
    })
}

pub(super) fn needs_read(bp: &SiteBlueprintV1) -> bool {
    fn logical(v: &Value) -> bool {
        match v {
            Value::String(s) => opendash_core::blueprint::references::portable_prefix(s),
            Value::Array(a) => a.iter().any(logical),
            Value::Object(m) => m.values().any(logical),
            _ => false,
        }
    }
    let has = |fields: &Option<BTreeMap<String, Value>>, blocks: &Option<Vec<Value>>| {
        fields.iter().flat_map(|m| m.values()).any(logical)
            || blocks
                .iter()
                .flatten()
                .any(|b| logical(&b["props"]) || logical(&b["children"]))
    };
    bp.entries.iter().any(|e| has(&e.fields, &e.builder_blocks))
        || bp
            .commerce
            .iter()
            .flat_map(|c| &c.products)
            .any(|p| has(&p.fields, &p.builder_blocks))
        || bp
            .theme
            .iter()
            .flat_map(|t| t.options.iter())
            .flat_map(|m| m.values())
            .any(logical)
}
