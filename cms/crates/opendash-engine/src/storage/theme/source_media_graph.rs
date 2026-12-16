//! Pure, bounded projection. Shop-only reachability stays separate from ordinary pages.
use super::*;
use crate::storage::overrides;
use opendash_core::{
    block_schema::RegisteredBlockSchema,
    builder::{BlockNode, BuilderDocument},
    field_schema::{
        FieldSpec, FieldType, PublicExposure, collect_public_media_ids, evaluate_conditions,
    },
    registry::{DeclarationState, RegistryCatalog},
};
use serde_json::Value;
use std::collections::BTreeSet;

pub(super) type Catalog = RegistryCatalog<RegisteredBlockSchema>;
pub(super) type Sources = BTreeMap<String, Source>;
#[derive(Serialize, Deserialize, Default)]
pub(super) struct Source {
    calls: BTreeSet<String>,
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    shop_calls: BTreeSet<String>,
    document: Option<BuilderDocument>,
}

pub(super) fn virtual_commerce_shop_source() -> Source {
    Source {
        calls: BTreeSet::from(["part:header".to_owned(), "part:footer".to_owned()]),
        shop_calls: BTreeSet::new(),
        document: Some(overrides::default_commerce_shop_document()),
    }
}

pub(super) fn core_page_layout_source(
    layout: &opendash_core::theme::CorePageLayout,
    catalog: &Catalog,
    manifest: &ThemeManifest,
) -> ApiResult<Source> {
    let mut target = opendash_core::theme::TemplateCandidate::new(
        opendash_core::theme::TemplateCandidateKind::PageLayout,
    );
    target.layout_key = Some(layout.key.to_owned());
    let ctx = crate::theme::builder_context_for_manifest(&target, Some(manifest));
    let document = crate::theme::parse_optional_layout_region_preserving_inactive(
        layout.html,
        catalog,
        &ctx,
    )
    .map_err(|_| {
        ApiError::bad_request(format!(
            "Invalid core page layout region in page_layout:{}",
            layout.key
        ))
    })?
    .map(|parsed| parsed.document);
    let calls = if layout.chrome == opendash_core::theme::PageLayoutChrome::Default {
        BTreeSet::from(["part:header".to_owned(), "part:footer".to_owned()])
    } else {
        BTreeSet::new()
    };
    Ok(Source {
        calls,
        shop_calls: BTreeSet::new(),
        document,
    })
}
#[derive(Default)]
pub(super) struct Graph {
    pub nodes: Vec<(String, String, String, String, String)>,
    pub edges: BTreeSet<(String, String)>,
    pub paths: BTreeSet<(String, String)>,
    pub links: BTreeSet<(String, String, String, bool)>,
    pub patterns: BTreeSet<(i64, String)>,
}
#[derive(Debug, PartialEq, Eq)]
enum ShopLimit {
    Nodes,
    Edges,
    Paths,
    CycleOrDepth,
}

const SHOP_ROOT: &str = "@commerce/shop";
const MAX_NODES: usize = 4096;
const MAX_EDGES: usize = 16384;
const MAX_PAIRS: usize = 65536;
fn limit() -> ApiError {
    ApiError::bad_request("Theme media graph exceeds the permitted size or nesting depth")
}

pub(super) fn capture(theme: &ActiveTheme, catalog: &Catalog) -> ApiResult<Sources> {
    let mut out = Sources::new();
    for (key, raw) in theme
        .templates
        .iter()
        .map(|(k, v)| (k.clone(), v))
        .chain(
            theme
                .page_layouts
                .iter()
                .map(|(k, v)| (format!("page_layout:{k}"), v)),
        )
        .chain(theme.parts.iter().map(|(k, v)| (format!("part:{k}"), v)))
    {
        if out.len() >= MAX_NODES {
            return Err(limit());
        }
        let Ok(target) = overrides::target_from_key(&key) else {
            continue;
        };
        let mut source = Source::default();
        if let Some(part) = target.part_key.as_deref()
            && crate::theme::is_builder_part(theme, part)
        {
            source.document = overrides::theme_part_document(Some(theme), &target, catalog)?;
        } else {
            let ctx = crate::theme::builder_context_for_manifest(&target, Some(&theme.manifest));
            let region =
                crate::theme::parse_optional_layout_region_preserving_inactive(raw, catalog, &ctx)
                    .map_err(|_| {
                        ApiError::bad_request(format!("Invalid theme media region in {key}"))
                    })?;
            let shell = region
                .as_ref()
                .map_or(raw.as_str(), |v| v.compiled_source.as_str());
            let calls = source_media_calls::classify(shell, &key, theme);
            if calls.opaque {
                eprintln!("Theme media: skipped non-static part call in {key}");
            }
            source.calls = calls.direct;
            source.shop_calls = calls.shop;
            if calls.content {
                source.document = region.map(|v| v.document);
            }
        }
        out.insert(key, source);
    }
    Ok(out)
}

type Values = BTreeMap<String, Value>;
fn visible(fields: &[FieldSpec], values: &Values, root: &[FieldSpec], props: &Values) -> Values {
    let mut out = Values::new();
    for f in fields {
        if f.is_ui_only()
            || f.is_withdrawn()
            || f.effective_acl().2 != PublicExposure::Public
            || !evaluate_conditions(f.conditions.as_ref(), fields, values, root, props)
        {
            continue;
        }
        let Some(v) = values.get(&f.key) else {
            continue;
        };
        let nested = |obj: &Value| -> Value {
            let Some(map) = obj.as_object() else {
                return Value::Null;
            };
            let values = map.clone().into_iter().collect();
            Value::Object(
                visible(&f.fields, &values, root, props)
                    .into_iter()
                    .collect(),
            )
        };
        out.insert(
            f.key.clone(),
            match f.field_type {
                FieldType::Group => nested(v),
                FieldType::Repeater => {
                    Value::Array(v.as_array().into_iter().flatten().map(nested).collect())
                }
                _ => v.clone(),
            },
        );
    }
    out
}

impl Graph {
    fn walk(&mut self, key: &str, blocks: &[BlockNode], catalog: &Catalog, effective: bool) {
        for block in blocks {
            let Some(def) = catalog.get(&block.block_id) else {
                continue;
            };
            let schema = &def.descriptor.schema;
            let values = schema.apply_field_defaults(&block.props);
            let show = effective
                && def.status == ProviderStatus::Active
                && def.declaration_state == DeclarationState::Declared
                && !block
                    .meta
                    .as_ref()
                    .and_then(|m| m.visibility.as_ref())
                    .is_some_and(|v| v.hide_desktop && v.hide_tablet && v.hide_mobile);
            let props = visible(&schema.fields, &values, &schema.fields, &values);
            let refs = collect_public_media_ids(&schema.fields, &props, false);
            for (role, ids) in [
                ("image", refs.image_ids),
                ("video", refs.video_ids),
                ("file", refs.file_ids),
                ("any", refs.any_ids),
            ] {
                for media in ids {
                    self.links.insert((media, key.into(), role.into(), show));
                }
            }
            if show {
                for part in schema.collect_template_part_keys(&props) {
                    self.edges.insert((key.into(), format!("part:{part}")));
                }
                if block.block_id == "core/template-part"
                    && let Some(part) = props.get("part_key").and_then(Value::as_str)
                {
                    self.edges.insert((key.into(), format!("part:{part}")));
                }
                for pattern in schema.collect_pattern_ids(&props) {
                    self.patterns.insert((pattern, key.into()));
                }
            }
            self.walk(
                key,
                &block.children,
                catalog,
                show && !block.is_bound_accordion(),
            );
        }
    }

    pub(super) fn build(
        sources: Sources,
        mut overrides: BTreeMap<String, (i64, i64, String)>,
        catalog: &Catalog,
        manifest: &ThemeManifest,
    ) -> ApiResult<Self> {
        let mut g = Self::default();
        let mut roots = Vec::new();
        let mut shop = BTreeSet::new();
        let mut builders = BTreeSet::new();
        for (key, source) in sources {
            let target = overrides::target_from_key(&key)?;
            let part = target.part_key.is_some();
            if key == "page" {
                shop = source.shop_calls;
            }
            let builder = target.part_key.as_ref().is_some_and(|k| {
                manifest.part_formats.get(k) == Some(&opendash_core::theme::ThemePartFormat::Blocks)
            }) && source.document.is_some();
            if !part {
                roots.push(key.clone())
            }
            let mut identity = "source".to_string();
            let replacement = overrides.remove(&key).filter(|_| source.document.is_some());
            if !part || replacement.is_none() {
                for child in source.calls {
                    g.edges.insert((key.clone(), child));
                }
            }
            let mut valid = replacement.is_none();
            if let Some(doc) = source.document {
                g.walk(&key, &doc.blocks, catalog, replacement.is_none());
            }
            if let Some((id, version, raw)) = replacement {
                identity = format!("override:{id}:{version}");
                if let Ok(doc) =
                    overrides::decode_layout_payload(&raw, overrides::layout_region(&target))
                {
                    let ctx = crate::theme::builder_context_for_manifest(&target, Some(manifest));
                    if doc
                        .validate_for_save_with_html_policy(catalog, &ctx, Some(&doc), true)
                        .is_ok()
                    {
                        valid = true;
                        g.walk(&key, &doc.blocks, catalog, true);
                    }
                }
            }
            if builder && valid {
                builders.insert(key.clone());
            }
            g.nodes.push((
                key,
                serde_json::to_value(target.kind)?
                    .as_str()
                    .unwrap_or_default()
                    .into(),
                serde_json::to_string(&target)?,
                overrides::layout_region(&target).unwrap_or_default().into(),
                identity,
            ));
            if g.edges.len() > MAX_EDGES || g.nodes.len() > MAX_NODES {
                return Err(limit());
            }
        }
        g.reach(&roots)?;
        if let Err(reason) = g.add_shop(shop, &builders) {
            eprintln!("Theme media: omitted Shop projection ({reason:?})");
        }
        Ok(g)
    }

    // Stage the new root independently so a theme at the old limits can
    // still start. Only the original graph owns links and deletion pins.
    fn add_shop(
        &mut self,
        mut calls: BTreeSet<String>,
        builders: &BTreeSet<String>,
    ) -> Result<(), ShopLimit> {
        calls.retain(|k| builders.contains(k));
        if calls.is_empty() {
            return Ok(());
        }
        if self.nodes.len() >= MAX_NODES {
            return Err(ShopLimit::Nodes);
        }
        if self.edges.len() + calls.len() > MAX_EDGES {
            return Err(ShopLimit::Edges);
        }

        // An ordinary part may be shared with HTML. Do not cross an HTML
        // boundary or an invalid override anywhere along the Shop path.
        let mut staged = Self::default();
        for (parent, child) in &self.edges {
            if builders.contains(parent) && builders.contains(child) {
                staged.edges.insert((parent.clone(), child.clone()));
            }
        }
        let root = SHOP_ROOT.to_owned();
        staged
            .edges
            .extend(calls.into_iter().map(|key| (root.clone(), key)));
        staged
            .reach(std::slice::from_ref(&root))
            .map_err(|_| ShopLimit::CycleOrDepth)?;
        if self.paths.len() + staged.paths.len() > MAX_PAIRS {
            return Err(ShopLimit::Paths);
        }
        self.nodes.push((
            root.clone(),
            "commerce_shop".into(),
            "{}".into(),
            String::new(),
            "source".into(),
        ));
        self.edges.extend(
            staged
                .edges
                .into_iter()
                .filter(|(parent, _)| parent == SHOP_ROOT),
        );
        self.paths.append(&mut staged.paths);
        Ok(())
    }

    fn reach(&mut self, roots: &[String]) -> ApiResult<()> {
        let mut edges = BTreeMap::<&str, Vec<&str>>::new();
        for (p, c) in &self.edges {
            edges.entry(p).or_default().push(c);
        }
        for root in roots {
            let mut seen = BTreeMap::new();
            let mut stack = vec![(root.as_str(), 0)];
            while let Some((node, depth)) = stack.pop() {
                if depth > 8 {
                    return Err(limit());
                }
                if seen.get(node).is_some_and(|&prior| prior >= depth) {
                    continue;
                }
                seen.insert(node, depth);
                self.paths.insert((node.into(), root.clone()));
                if self.paths.len() > MAX_PAIRS {
                    return Err(limit());
                }
                if let Some(children) = edges.get(node) {
                    stack.extend(children.iter().map(|&child| (child, depth + 1)));
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn legacy_sources_and_shop_only_boundaries() {
        let old: Source = serde_json::from_str(r#"{"calls":[],"document":null}"#).unwrap();
        assert!(old.shop_calls.is_empty());
        let mut g = Graph::default();
        for (p, c) in [
            ("index", "html"),
            ("a", "html"),
            ("html", "private"),
            ("a", "b"),
            ("b", "c"),
            ("c", "invalid"),
        ] {
            g.edges.insert((p.into(), c.into()));
        }
        g.reach(&["index".into()]).unwrap();
        g.add_shop(
            BTreeSet::from(["a".into(), "html".into()]),
            &BTreeSet::from(["a".into(), "b".into(), "c".into(), "private".into()]),
        )
        .unwrap();
        assert!(g.paths.contains(&("private".into(), "index".into())));
        for key in ["a", "b", "c"] {
            assert!(g.paths.contains(&(key.into(), SHOP_ROOT.into())));
        }
        for key in ["html", "private", "invalid"] {
            assert!(!g.paths.contains(&(key.into(), SHOP_ROOT.into())));
        }
    }

    #[test]
    fn shop_budget_failure_preserves_the_normal_graph() {
        let builders: BTreeSet<_> = (1..=9).map(|n| n.to_string()).collect();
        let project = |g: &mut Graph| g.add_shop(BTreeSet::from(["1".into()]), &builders);
        for reason in [
            "node budget",
            "edge budget",
            "path budget",
            "depth",
            "cycle",
        ] {
            let mut g = Graph::default();
            g.paths.insert(("header".into(), "index".into()));
            match reason {
                "node budget" => g.nodes.resize_with(MAX_NODES, Default::default),
                "edge budget" => g
                    .edges
                    .extend((0..MAX_EDGES).map(|n| ("index".into(), n.to_string()))),
                "path budget" => g
                    .paths
                    .extend((1..MAX_PAIRS).map(|n| (n.to_string(), "index".into()))),
                "depth" => g
                    .edges
                    .extend((1..9).map(|n| (n.to_string(), (n + 1).to_string()))),
                _ => {
                    g.edges.insert(("1".into(), "1".into()));
                }
            }
            let counts = (g.nodes.len(), g.edges.len(), g.paths.len());
            assert!(project(&mut g).is_err(), "{reason}");
            assert_eq!(counts, (g.nodes.len(), g.edges.len(), g.paths.len()));
            assert!(g.paths.contains(&("header".into(), "index".into())));
        }
        let mut g = Graph::default();
        g.edges
            .extend((1..8).map(|n| (n.to_string(), (n + 1).to_string())));
        project(&mut g).unwrap();
        assert!(g.paths.contains(&("8".into(), SHOP_ROOT.into())));
    }

    #[test]
    fn shared_parts_survive_one_mask_and_reject_cycles() {
        let mut g = Graph::default();
        let roots = vec!["index".into()];
        for (p, c) in [("index", "a"), ("index", "b"), ("a", "c"), ("b", "c")] {
            g.edges.insert((p.into(), c.into()));
        }
        for (p, expected) in [("a", true), ("b", false)] {
            g.edges.remove(&(p.into(), "c".into()));
            g.paths.clear();
            g.reach(&roots).unwrap();
            assert_eq!(g.paths.contains(&("c".into(), "index".into())), expected);
        }
        g.edges.insert(("a".into(), "index".into()));
        assert!(g.reach(&roots).is_err());
    }
    #[test]
    fn root_node_budget() {
        let mut g = Graph::default();
        let roots: Vec<_> = (0..256).map(|i| format!("root{i}")).collect();
        for root in &roots {
            g.edges.insert((root.clone(), "shared".into()));
        }
        for i in 0..254 {
            g.edges.insert(("shared".into(), format!("part:{i}")));
        }
        let start = std::time::Instant::now();
        g.reach(&roots).unwrap();
        assert_eq!(g.paths.len(), MAX_PAIRS);
        eprintln!(
            "{} theme media paths in {:?}",
            g.paths.len(),
            start.elapsed()
        );
        g.edges.insert(("shared".into(), "extra".into()));
        assert!(g.reach(&roots).is_err());
    }
}
