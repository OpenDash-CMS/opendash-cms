//! Read-only inventory of the exact documents admitted by the static audit.
use super::source_media_graph::Catalog;
use opendash_core::{
    builder::{BlockNode, BuilderDocument, NodeEditPolicy, canonical_legacy_block_id},
    field_schema::{FieldSpec, FieldType, SelectOptionsSource},
    registry::{DeclarationState, ProviderStatus},
};
use serde_json::{Value, json};

const TARGETS: usize = 200;
const BLOCKS: usize = 500;
const REFERENCES: usize = 500;
const REPORT_BYTES: usize = 512 * 1024;

#[derive(Default)]
pub(super) struct Inventory {
    pub(super) page: Option<super::audit_pages::Page>,
    flags: std::collections::VecDeque<bool>,
    targets: Vec<Value>,
    blocks: Vec<Value>,
    references: Vec<Value>,
    scanned: [usize; 3],
    pub(super) interrupted: bool,
}

fn policy(p: Option<NodeEditPolicy>) -> &'static str {
    match p {
        Some(NodeEditPolicy::Locked) => "locked",
        Some(NodeEditPolicy::Structure) => "structure",
        None => "none",
    }
}

fn reference_kind(field: &FieldSpec, v: &Value) -> Option<&'static str> {
    use FieldType::*;
    use SelectOptionsSource::*;
    match field.field_type {
        EntryRef if v.as_i64()? > 0 => Some("entry"),
        TermRef if v.as_i64()? > 0 => Some("term"),
        Media | Gallery if crate::storage::media::valid_media_id(v.as_str()?) => Some("media"),
        Select => match field.options_source? {
            Menus if opendash_core::id::valid_menu_key(v.as_str()?) => Some("menu_key"),
            Patterns if v.as_str()?.parse::<i64>().ok()? > 0 => Some("pattern"),
            ContactForms if v.as_str()?.parse::<i64>().ok()? > 0 => Some("contact_form"),
            _ => None,
        },
        _ => None,
    }
}

fn annotate(nodes: &[BlockNode], flags: &mut std::collections::VecDeque<bool>) -> bool {
    let mut protected = false;
    for node in nodes {
        let at = flags.len();
        flags.push_back(false);
        let child = annotate(&node.children, flags);
        flags[at] = child;
        protected |= child || node.meta.as_ref().is_some_and(|m| m.edit_policy.is_some());
    }
    protected
}
impl Inventory {
    pub(super) fn flush(&mut self) {
        if let Some(page) = &mut self.page
            && let Some(t) = self.targets.pop()
        {
            page.emit(0, &t)
        }
    }
    pub(super) fn expired(&self) -> bool {
        self.page.as_ref().is_some_and(|p| p.expired())
    }
    pub(super) fn bind(&mut self, raw: &str) {
        if let Some(page) = &mut self.page {
            page.bind(raw.as_bytes())
        }
    }

    // Start before parsing so even a failed decode has exactly one target.
    pub(super) fn begin(&mut self, check: &str, target: &str) {
        self.flush();
        self.scanned[0] += 1;
        if self.page.is_some() || self.scanned[0] <= TARGETS {
            self.targets
                .push(json!({"check":check,"target":target,"kind":"invalid",
                "canonical_target_key":null,"region_key":null,"outside_region":null,
                "opaque":true,"block_count":0}));
        }
    }

    pub(super) fn describe(
        &mut self,
        kind: &str,
        key: Option<&str>,
        region: Option<&str>,
        outside: Option<bool>,
    ) {
        if self.page.is_some() || self.scanned[0] <= TARGETS {
            let row = self.targets.last_mut().unwrap();
            row["kind"] = json!(kind);
            row["canonical_target_key"] = json!(key);
            row["region_key"] = json!(region);
            row["outside_region"] = json!(outside);
            row["opaque"] = json!(matches!(kind, "invalid" | "html"));
        }
    }

    pub(super) fn document(&mut self, doc: &BuilderDocument, catalog: &Catalog) {
        if self.page.is_some() {
            annotate(&doc.blocks, &mut self.flags);
            self.targets.last_mut().unwrap()["block_count"] = self.flags.len().into();
            self.page
                .as_mut()
                .unwrap()
                .emit(0, self.targets.last().unwrap());
        }
        let start = self.scanned[1];
        for (i, node) in doc.blocks.iter().enumerate() {
            self.visit(node, catalog, &format!("blocks[{i}]"), None);
        }
        if self.page.is_some() {
            self.targets.clear();
            self.blocks.clear();
        } else if self.scanned[0] <= TARGETS {
            self.targets.last_mut().unwrap()["block_count"] = json!(self.scanned[1] - start);
        }
    }

    // The validation stack visits siblings in reverse order. Keep independent
    // preorder for display, then annotate ancestors on the return path.
    fn visit(
        &mut self,
        node: &BlockNode,
        catalog: &Catalog,
        path: &str,
        inherited: Option<NodeEditPolicy>,
    ) -> bool {
        if self.expired() {
            return false;
        }
        let local = node.meta.as_ref().and_then(|m| m.edit_policy);
        let effective = if inherited == Some(NodeEditPolicy::Locked) {
            inherited
        } else {
            local.or(inherited)
        };
        let id = canonical_legacy_block_id(&node.block_id);
        let reg = catalog.get(id);
        let active = reg.filter(|r| {
            r.status == ProviderStatus::Active && r.declaration_state == DeclarationState::Declared
        });
        let index = self.scanned[1];
        self.scanned[1] += 1;
        if self.page.is_some() || (index < BLOCKS && self.scanned[0] <= TARGETS) {
            let t = self.targets.last().unwrap();
            let named = node
                .meta
                .as_ref()
                .and_then(|m| m.name.as_deref())
                .is_some_and(|n| {
                    !n.trim().is_empty()
                        && n.chars().count() <= 80
                        && !n.chars().any(char::is_control)
                });
            if self.page.is_some() {
                self.blocks.clear()
            }
            self.blocks.push(json!({
                "check":t["check"],"target":t["target"],"path":path,
                "block_type":reg.map(|_|id),"named":named,"opaque":id=="core/html" || active.is_none(),
                "local_policy":policy(local),"inherited_policy":policy(inherited),
                "effective_policy":policy(effective),"protected_descendant":self.flags.pop_front().unwrap_or(false)
            }));
            if let Some(page) = &mut self.page {
                page.emit(1, &self.blocks[0])
            }
        }
        if let Some(r) = active {
            for spec in &r.descriptor.schema.fields {
                let key = if id == "core/list"
                    && spec.key == "include_ids"
                    && !node.props.contains_key("include_ids")
                {
                    "entry_ids"
                } else {
                    &spec.key
                };
                if let Some(value) = node.props.get(key) {
                    self.field(index, spec, value, &format!("{path}.props.{key}"));
                }
            }
        }
        let mut protected = false;
        for (i, child) in node.children.iter().enumerate() {
            protected |= self.visit(child, catalog, &format!("{path}.children[{i}]"), effective);
        }
        if self.page.is_none()
            && let Some(row) = self.blocks.get_mut(index)
        {
            row["protected_descendant"] = json!(protected);
        }
        protected || local.is_some()
    }

    fn field(&mut self, block: usize, spec: &FieldSpec, value: &Value, path: &str) {
        use FieldType::*;
        if spec.is_withdrawn() {
            return;
        }
        let many = matches!(spec.field_type, Repeater | Gallery) || spec.multiple;
        let items = if many {
            let Some(items) = value.as_array() else {
                return;
            };
            items.as_slice()
        } else {
            std::slice::from_ref(value)
        };
        for (i, v) in items.iter().enumerate() {
            if self.expired() {
                return;
            }
            let at = if many {
                format!("{path}[{i}]")
            } else {
                path.to_owned()
            };
            if matches!(spec.field_type, Group | Repeater) {
                for sub in &spec.fields {
                    if let Some(item) = v.get(&sub.key) {
                        self.field(block, sub, item, &format!("{at}.{}", sub.key));
                    }
                }
            } else if let Some(kind) = reference_kind(spec, v) {
                self.scanned[2] += 1;
                if let Some(page) = &mut self.page {
                    let b = &self.blocks[0];
                    page.emit(2,&json!({"check":b["check"],"target":b["target"],"block_path":b["path"],"path":at,"kind":kind}));
                } else if self.scanned[2] <= REFERENCES
                    && let Some(b) = self.blocks.get(block)
                {
                    self.references
                        .push(json!({"check":b["check"],"target":b["target"],
                        "block_path":b["path"],"path":at,"kind":kind}));
                }
            }
        }
    }

    pub(super) fn response(mut self, report: Value) -> crate::error::ApiResult<Value> {
        self.flush();
        if let Some(page) = self.page.take() {
            page.finish(report, self.scanned, self.interrupted)
        } else {
            Ok(self.finish(report))
        }
    }

    pub(super) fn finish(self, mut report: Value) -> Value {
        let [targets, blocks, references] = self.scanned;
        let omitted = [
            targets - self.targets.len(),
            blocks - self.blocks.len(),
            references - self.references.len(),
        ];
        let truncated = self.interrupted || omitted != [0; 3];
        report["editability"] = json!({
            "version":1,"targets":self.targets,"blocks":self.blocks,"references":self.references,
            "scanned":{"targets":targets,"blocks":blocks,"references":references},
            "omitted":{"targets":omitted[0],"blocks":omitted[1],"references":omitted[2]},
            "truncated":truncated
        });
        if truncated {
            mark_truncated(&mut report);
        }
        bound(&mut report, REPORT_BYTES);
        report
    }
}

fn mark_truncated(report: &mut Value) {
    report["truncated"] = true.into();
    if report["status"] == "pass" {
        report["status"] = "review".into();
    }
}

// Account for each serialized row and separator once. Recheck after updating
// flags and counters, whose decimal widths can change at a boundary.
fn bound(report: &mut Value, limit: usize) {
    for key in ["references", "blocks", "targets", "diagnostics"] {
        loop {
            let bytes = serde_json::to_vec(report).unwrap().len();
            if bytes <= limit {
                return;
            }
            let inventory = key != "diagnostics";
            let list = if inventory {
                &mut report["editability"][key]
            } else {
                &mut report[key]
            };
            let rows = list.as_array_mut().unwrap();
            if rows.is_empty() {
                break;
            }
            let before = rows.len();
            let mut removed = 0;
            while removed < bytes - limit
                && let Some(row) = rows.pop()
            {
                removed += row.to_string().len() + usize::from(!rows.is_empty());
            }
            let count = before - rows.len();
            if inventory {
                let edit = &mut report["editability"];
                edit["truncated"] = true.into();
                let n = &mut edit["omitted"][key];
                *n = json!(n.as_u64().unwrap() + count as u64);
            }
            mark_truncated(report);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use opendash_core::{block_schema::RegisteredBlockSchema, registry::ResourceOwner};

    fn catalog() -> Catalog {
        let mut catalog = Catalog::new();
        let plugin = ResourceOwner::Plugin("disabled".into());
        for (id, owner) in [
            ("core/list", ResourceOwner::Core),
            ("disabled/widget", plugin.clone()),
        ] {
            let schema = serde_json::from_value(json!({
                "id":id,"title":"List","category":"layout","render":"native","schema_version":1,
                "fields":[
                    {"type":"entry_ref","key":"include_ids","multiple":true},
                    {"type":"group","key":"nested","fields":[
                        {"type":"repeater","key":"rows","fields":[
                           {"type":"term_ref","key":"category"},
                           {"type":"gallery","key":"gallery"},
                           {"type":"media","key":"image"}
                        ]}
                    ]},
                    {"type":"select","key":"menu","options_source":"menus"},
                    {"type":"select","key":"slot","options_source":"menu_slots"},
                    {"type":"select","key":"form","options_source":"contact_forms"},
                    {"type":"select","key":"pattern","options_source":"patterns"}
                ]
            }))
            .unwrap();
            catalog
                .register(id, owner, RegisteredBlockSchema { schema })
                .unwrap();
        }
        catalog.deactivate_owner(&plugin);
        catalog
    }

    fn doc(blocks: Value) -> BuilderDocument {
        serde_json::from_value(json!({"schema_version":1,"blocks":blocks})).unwrap()
    }

    fn base() -> Value {
        json!({"status":"pass","diagnostics":[],"truncated":false})
    }

    #[test]
    fn typed_occurrences_and_original_alias_paths() {
        let mut inv = Inventory::default();
        inv.begin("source", "single");
        let sha = "b".repeat(64);
        let input = doc(json!([
            {"id":"private-node","block_id":"core/list","props":{
                "include_ids":[4,4,-1,0,"3","$product:bowl",2.5],"entry_ids":[5],
                "nested":{"rows":[{"category":9,"gallery":[sha,sha,"bad"],"image":sha},{"category":10}]},
                "menu":"primary_nav","slot":"primary_nav","form":"22","pattern":"45"
            }},
            {"id":"second","block_id":"core/list","props":{"entry_ids":[3],"menu":"$menu:primary_nav","form":"0","pattern":"slug"}}
        ]));
        inv.document(&input, &catalog());
        let kinds: Vec<_> = inv
            .references
            .iter()
            .map(|r| r["kind"].as_str().unwrap())
            .collect();
        assert_eq!(
            kinds,
            [
                "entry",
                "entry",
                "term",
                "media",
                "media",
                "media",
                "term",
                "menu_key",
                "contact_form",
                "pattern",
                "entry"
            ]
        );
        assert_eq!(inv.references[1]["path"], "blocks[0].props.include_ids[1]");
        assert_eq!(
            inv.references[4]["path"],
            "blocks[0].props.nested.rows[0].gallery[1]"
        );
        assert_eq!(inv.references[10]["path"], "blocks[1].props.entry_ids[0]");
        let raw = inv.finish(base()).to_string();
        for hidden in ["primary_nav", "private-node", &sha] {
            assert!(!raw.contains(hidden));
        }
    }

    #[test]
    fn opaque_parents_preserve_preorder_and_inherited_locks() {
        let mut inv = Inventory::default();
        inv.begin("documents", "entry:1");
        inv.document(&doc(json!([
            {"id":"a","block_id":"absent/type","meta":{"name":"bad\nlabel"},"children":[
                {"id":"b","block_id":"disabled/widget","props":{"include_ids":[3]},"meta":{"edit_policy":"locked","name":"private-label"},"children":[
                    {"id":"c","block_id":"core/list","props":{"include_ids":[5]},"meta":{"edit_policy":"structure"}}
                ]}
            ]},
            {"id":"d","block_id":"core/html","meta":{"name":"x".repeat(81)}}
        ])), &catalog());
        assert_eq!(inv.blocks[0]["block_type"], Value::Null);
        assert_eq!(inv.blocks[0]["named"], false);
        assert_eq!(inv.blocks[0]["protected_descendant"], true);
        assert_eq!(inv.blocks[1]["opaque"], true);
        assert_eq!(inv.blocks[1]["named"], true);
        assert_eq!(inv.blocks[2]["local_policy"], "structure");
        assert_eq!(inv.blocks[2]["inherited_policy"], "locked");
        assert_eq!(inv.blocks[2]["effective_policy"], "locked");
        assert_eq!(inv.blocks[3]["named"], false);
        assert_eq!(inv.references.len(), 1);
        assert_eq!(
            inv.references[0]["block_path"],
            "blocks[0].children[0].children[0]"
        );
        assert!(!inv.finish(base()).to_string().contains("private-label"));
    }

    #[test]
    fn prefixes_keep_parents_and_counts() {
        let catalog = catalog();
        let mut inv = Inventory::default();
        let input =
            doc(json!([{"id":"item","block_id":"core/list","props":{"include_ids":[1,2]}}]));
        for i in 0..=TARGETS {
            inv.begin("documents", &format!("entry:{i}"));
            if i == 0 {
                for _ in 0..BLOCKS {
                    inv.document(&input, &catalog);
                }
            } else {
                inv.document(&input, &catalog);
            }
        }
        let result = inv.finish(base());
        assert_eq!(result["status"], "review");
        let e = &result["editability"];
        assert_eq!(
            e["omitted"],
            json!({"targets":1,"blocks":200,"references":900})
        );
        assert_eq!(e["targets"][199]["target"], "entry:199");
        assert_eq!(e["references"][499]["target"], "entry:0");
        let mut inv = Inventory::default();
        for _ in 0..=TARGETS {
            inv.begin("source", "single");
        }
        inv.document(&input, &catalog);
        assert!(inv.blocks.is_empty() && inv.references.is_empty());
    }

    #[test]
    fn limits_are_inclusive_and_distinguish_scanned_from_unread() {
        let catalog = catalog();
        for delta in [-1isize, 0, 1] {
            let mut inv = Inventory::default();
            for i in 0..TARGETS.checked_add_signed(delta).unwrap() {
                inv.begin("documents", &format!("entry:{i}"));
            }
            let report = inv.finish(base());
            assert_eq!(report["truncated"], delta > 0);
            assert_eq!(
                report["editability"]["omitted"]["targets"],
                usize::from(delta > 0)
            );
            for refs in [true, false] {
                let mut inv = Inventory::default();
                inv.begin("source", "index");
                let (key, cap) = if refs {
                    ("references", REFERENCES)
                } else {
                    ("blocks", BLOCKS)
                };
                let n = cap.checked_add_signed(delta).unwrap();
                let blocks: Vec<_> = if refs {
                    vec![
                        json!({"id":"list","block_id":"core/list","props":{"include_ids":vec![3;n]}}),
                    ]
                } else {
                    (0..n)
                        .map(|i| json!({"id":format!("item-{i}"),"block_id":"core/list"}))
                        .collect()
                };
                inv.document(&doc(json!(blocks)), &catalog);
                let r = inv.finish(base());
                assert_eq!(r["truncated"], delta > 0);
                assert_eq!(r["editability"]["scanned"][key], n);
                assert_eq!(r["editability"][key].as_array().unwrap().len(), n.min(cap));
                assert_eq!(r["editability"]["omitted"][key], n.saturating_sub(cap));
            }
        }
        let report = Inventory {
            interrupted: true,
            ..Default::default()
        }
        .finish(base());
        assert_eq!(report["status"], "review");
        assert_eq!(report["editability"]["omitted"]["targets"], 0);
    }

    #[test]
    fn exact_compact_budget_and_diagnostic_priority() {
        let mut r = Inventory::default().finish(base());
        r["diagnostics"] = json!([{"message":"đẹp \" \n".repeat(90)}]);
        for name in ["targets", "blocks", "references"] {
            r["editability"][name] = json!([{"text":"ậ".repeat(16)}]);
            r["editability"]["scanned"][name] = json!(1);
        }
        let len = r.to_string().len();
        for limit in [len, len + 1] {
            let mut copy = r.clone();
            bound(&mut copy, limit);
            assert_eq!(copy, r);
        }
        bound(&mut r, len - 1);
        assert_eq!(r["editability"]["omitted"]["references"], 1);
        assert_eq!(r["editability"]["blocks"].as_array().unwrap().len(), 1);
        r["status"] = json!("fail");
        r["diagnostics"][0]["message"] = json!("ế".repeat(REPORT_BYTES));
        bound(&mut r, REPORT_BYTES);
        assert!(r.to_string().len() <= REPORT_BYTES);
        assert_eq!(r["status"], "fail");
        assert_eq!(
            r["editability"]["omitted"],
            json!({"references":1,"blocks":1,"targets":1})
        );
        assert_eq!(r["diagnostics"], json!([]));
    }
}
