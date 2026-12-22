use super::*;
use crate::block_schema::BlockSchema;

struct PrevNodeInfo<'a> {
    node: &'a BlockNode,
    parent_id: Option<&'a str>,
    subtree_ids: HashSet<&'a str>,
}

fn index_previous_nodes_rec<'a>(
    nodes: &'a [BlockNode],
    parent_id: Option<&'a str>,
    out: &mut HashMap<&'a str, PrevNodeInfo<'a>>,
) -> HashSet<&'a str> {
    let mut level_subtree = HashSet::new();
    for node in nodes {
        let mut child_ids = index_previous_nodes_rec(&node.children, Some(node.id.as_str()), out);
        level_subtree.insert(node.id.as_str());
        level_subtree.extend(child_ids.iter().copied());
        child_ids.insert(node.id.as_str());
        out.insert(
            node.id.as_str(),
            PrevNodeInfo {
                node,
                parent_id,
                subtree_ids: child_ids,
            },
        );
    }
    level_subtree
}

struct ValidationWalk<'a> {
    catalog: &'a RegistryCatalog<RegisteredBlockSchema>,
    ctx: &'a BuilderContextTarget,
    prev_index: &'a HashMap<&'a str, PrevNodeInfo<'a>>,
    allow_unfiltered_html: bool,
    seen_ids: HashSet<&'a str>,
    fault: (usize, &'static str),
    node_count: usize,
    content_slots: usize,
    lists: usize,
    pattern_refs: usize,
}

#[derive(Default)]
struct LoopCounters {
    nodes: usize,
    third_party: usize,
}

impl<'a> ValidationWalk<'a> {
    fn visit_nodes(
        &mut self,
        nodes: &'a [BlockNode],
        depth: usize,
        parent_id: Option<&'a str>,
        parent_schema: Option<&'a BlockSchema>,
        inactive_ancestor_subtree: Option<&'a HashSet<&'a str>>,
        mut loop_scope: Option<(&mut LoopCounters, usize)>,
        in_popup: bool,
    ) -> Result<(), BuilderError> {
        if nodes.is_empty() {
            return Ok(());
        }
        if depth > MAX_BUILDER_DEPTH {
            return Err(BuilderError::Invalid("Builder exceeds max depth 8"));
        }
        for node in nodes {
            self.fault = (self.node_count, "builder.invalid_context");
            self.node_count += 1;
            if self.node_count > MAX_BUILDER_NODES {
                return Err(BuilderError::Invalid("Builder exceeds 512 nodes"));
            }
            if !valid_package_id(&node.id) {
                return Err(BuilderError::Invalid("Invalid Builder node ID"));
            }
            if !self.seen_ids.insert(node.id.as_str()) {
                return Err(BuilderError::Invalid("Duplicate Builder node ID"));
            }
            if !valid_namespaced_block_id(&node.block_id) {
                return Err(BuilderError::Invalid("Invalid Builder block_id"));
            }
            validate_node_meta(node.meta.as_ref())?;
            if node.block_id == "core/image"
                && node.props.get("loading").and_then(|v| v.as_str()) == Some("lazy")
                && node.props.get("fetchpriority").and_then(|v| v.as_str()) == Some("high")
            {
                return Err(BuilderError::Invalid(
                    "Lazy loading cannot use high fetch priority",
                ));
            }
            if node.block_id == "core/section" {
                let tag = node
                    .props
                    .get("tag")
                    .and_then(Value::as_str)
                    .unwrap_or("section");
                if !matches!(tag, "section" | "header" | "footer")
                    || (tag != "section"
                        && (parent_id.is_some() || !self.ctx.matches_token(&format!("part:{tag}"))))
                {
                    return Err(BuilderError::Invalid(
                        "Section landmark tag requires a matching root Header/Footer part",
                    ));
                }
            }

            if (node.block_id == "core/loop-item" || loop_scope.is_some())
                && node
                    .meta
                    .as_ref()
                    .and_then(|m| m.html_id.as_deref())
                    .is_some_and(|s| !s.is_empty())
            {
                return Err(BuilderError::Invalid(
                    "Loop item nodes cannot declare html_id",
                ));
            }

            if let Some((lc, rel_depth)) = loop_scope.as_mut().map(|(lc, rd)| (&mut **lc, *rd)) {
                if rel_depth > MAX_LOOP_ITEM_REL_DEPTH {
                    return Err(BuilderError::Invalid(
                        "Loop item exceeds max relative depth 4",
                    ));
                }
                lc.nodes += 1;
                if lc.nodes > MAX_LOOP_ITEM_NODES {
                    return Err(BuilderError::Invalid(
                        "Loop item exceeds max 16 descendant nodes",
                    ));
                }
            }

            match node.block_id.as_str() {
                "core/entry-content" => {
                    if self.ctx.matches_token("part") {
                        return Err(BuilderError::Invalid(
                            "Shared parts cannot contain entry content",
                        ));
                    }
                    self.content_slots += 1;
                    if self.content_slots > 1 {
                        return Err(BuilderError::Invalid(
                            "Builder allows at most one core/entry-content",
                        ));
                    }
                }
                "core/list" | "core/term-list" => {
                    self.lists += 1;
                    if self.lists > MAX_BUILDER_LISTS_PER_REQUEST {
                        return Err(BuilderError::Invalid("Builder exceeds 8 list blocks"));
                    }
                }
                "core/pattern-ref" => {
                    self.pattern_refs += 1;
                    if self.pattern_refs > MAX_BUILDER_PATTERN_INSTANCES {
                        return Err(BuilderError::Invalid(
                            "Builder exceeds 16 pattern-ref instances",
                        ));
                    }
                }
                _ => {}
            }

            if let Some(allowed_subtree) = inactive_ancestor_subtree {
                let prev = self
                    .prev_index
                    .get(node.id.as_str())
                    .ok_or(BuilderError::Invalid(
                        "Cannot insert node inside inactive container",
                    ))?;
                if !allowed_subtree.contains(node.id.as_str())
                    || prev.node.block_id != node.block_id
                    || prev.node.props != node.props
                {
                    return Err(BuilderError::Invalid(
                        "Cannot insert or mutate node inside inactive container",
                    ));
                }
                let next_loop = loop_scope.as_mut().map(|(lc, rd)| (&mut **lc, *rd + 1));
                self.visit_nodes(
                    &node.children,
                    depth + 1,
                    Some(node.id.as_str()),
                    None,
                    Some(allowed_subtree),
                    next_loop,
                    in_popup || node.block_id == "core/popup",
                )?;
                continue;
            }

            let canonical_id = node.block_id.as_str();
            let active_schema = self
                .catalog
                .get(canonical_id)
                .filter(|entry| {
                    entry.status == ProviderStatus::Active
                        && entry.declaration_state == DeclarationState::Declared
                })
                .map(|entry| &entry.descriptor.schema);

            self.fault.1 = "builder.unavailable_block";
            let Some(schema) = active_schema else {
                let prev = self
                    .prev_index
                    .get(node.id.as_str())
                    .ok_or(BuilderError::Invalid(
                        "Block descriptor is unavailable or inactive",
                    ))?;
                if prev.node.block_id.as_str() != canonical_id || prev.node.props != node.props {
                    return Err(BuilderError::Invalid(
                        "Cannot mutate props of inactive block",
                    ));
                }
                let same_parent = prev.parent_id == parent_id;
                if !same_parent
                    && let Some(ps) = parent_schema
                    && !(matches_pattern_list(ps.allowed_children.as_deref(), "*")
                        && matches_pattern_list(ps.allowed_children.as_deref(), canonical_id))
                {
                    return Err(BuilderError::Invalid(
                        "Target parent does not allow moving inactive block",
                    ));
                }
                let next_loop = loop_scope.as_mut().map(|(lc, rd)| (&mut **lc, *rd + 1));
                self.visit_nodes(
                    &node.children,
                    depth + 1,
                    Some(node.id.as_str()),
                    None,
                    Some(&prev.subtree_ids),
                    next_loop,
                    in_popup || node.block_id == "core/popup",
                )?;
                continue;
            };

            self.fault.1 = "builder.invalid_context";
            let effective_ctx = if loop_scope.is_some() {
                &BuilderContextTarget::LoopItem
            } else {
                self.ctx
            };
            if let Some((lc, _)) = loop_scope.as_mut().map(|(lc, rd)| (&mut **lc, *rd)) {
                if node.block_id.starts_with("core/") {
                    if !LOOP_ITEM_CORE_ALLOWLIST.contains(&node.block_id.as_str()) {
                        return Err(BuilderError::Invalid(
                            "Block is not allowed inside core/loop-item",
                        ));
                    }
                } else {
                    if !schema.is_loop_schema_compatible() {
                        return Err(BuilderError::Invalid(
                            "Third-party block is not compatible with core/loop-item",
                        ));
                    }
                    lc.third_party += 1;
                    if lc.third_party > MAX_THIRD_PARTY_BLOCKS_IN_LOOP {
                        return Err(BuilderError::Invalid(
                            "Loop item exceeds max 2 third-party blocks",
                        ));
                    }
                }
            }
            if !effective_ctx.allows_contexts(schema.allowed_contexts.as_deref()) {
                return Err(BuilderError::Invalid(
                    "Block is not allowed in this Builder context",
                ));
            }
            self.fault.1 = "builder.invalid_child";
            let parent_token = parent_schema.map_or("root", |ps| ps.id.as_str());
            if in_popup && node.block_id == "core/popup" {
                return Err(BuilderError::Invalid("Nested core/popup is not allowed"));
            }
            if !matches_pattern_list(schema.allowed_parents.as_deref(), parent_token) {
                return Err(BuilderError::Invalid(
                    "Block is not allowed under this parent",
                ));
            }
            if let Some(ps) = parent_schema
                && !matches_pattern_list(ps.allowed_children.as_deref(), canonical_id)
            {
                return Err(BuilderError::Invalid(
                    "Parent container forbids this child block",
                ));
            }
            if !schema.supports_children && !node.children.is_empty() {
                return Err(BuilderError::Invalid(
                    "Leaf block cannot contain child nodes",
                ));
            }

            let prev_props = self
                .prev_index
                .get(node.id.as_str())
                .filter(|prev| prev.node.block_id.as_str() == canonical_id)
                .map(|prev| &prev.node.props);
            self.fault.1 = "builder.invalid_field";
            if canonical_id == "core/list" {
                super::list_rules::validate_source(&node.props)?;
            }
            schema
                .validate_values_with_html_policy(
                    &node.props,
                    prev_props,
                    self.allow_unfiltered_html,
                )
                .map_err(BuilderError::Invalid)?;

            if canonical_id == "core/accordion" && node.is_bound_accordion() {
                for key in [
                    "taxonomy_key",
                    "field_key",
                    "title_key",
                    "body_key",
                    "link_key",
                ] {
                    let raw = node
                        .props
                        .get(key)
                        .and_then(Value::as_str)
                        .unwrap_or_default();
                    if !(key == "link_key" && raw.is_empty()) && !crate::id::valid_snake_key(raw) {
                        return Err(BuilderError::Invalid(
                            "Accordion bindings require literal field keys",
                        ));
                    }
                }
            }
            if canonical_id == "core/list" {
                super::list_rules::validate_list_cross_fields(&node.props)?;
            } else if node.block_id == "core/embed"
                && let Some(raw_url) = node.props.get("url").and_then(Value::as_str).map(str::trim)
                && !raw_url.is_empty()
                && sanitize_public_embed_url(raw_url).is_none()
            {
                return Err(BuilderError::Invalid("Invalid Builder embed URL"));
            } else if node.block_id == "core/button"
                && node.props.get("link_source").and_then(Value::as_str) == Some("option")
                && !node
                    .props
                    .get("option_key")
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .is_some_and(valid_button_option_key)
            {
                return Err(BuilderError::Invalid("Invalid Builder button option_key"));
            } else if node.block_id == "core/pattern-ref"
                && parse_positive_i64_prop(node.props.get("pattern_id")).is_none()
            {
                return Err(BuilderError::Invalid("Invalid Pattern reference ID"));
            } else if node.block_id == "core/contact-form" {
                let fid = node.props.get("form_id");
                let fslug = node.props.get("form_slug");
                let has_fid = fid.is_some_and(|v| {
                    !v.is_null() && !v.as_str().is_some_and(|s| s.trim().is_empty())
                });
                let has_slug = fslug.is_some_and(|v| {
                    !v.is_null() && !v.as_str().is_some_and(|s| s.trim().is_empty())
                });
                let valid_fid = parse_positive_i64_prop(fid).is_some();
                let valid_slug = fslug
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .is_some_and(|s| valid_kebab_segment_with_limit(s, 64));
                if (has_fid && !valid_fid)
                    || (has_slug && !valid_slug)
                    || (!valid_fid && !valid_slug)
                {
                    return Err(BuilderError::Invalid("Invalid Contact Form reference ID"));
                }
            } else if node.block_id == "core/template-part"
                && !node
                    .props
                    .get("part_key")
                    .and_then(Value::as_str)
                    .is_some_and(|key| valid_kebab_segment_with_limit(key, 64))
            {
                return Err(BuilderError::Invalid("Invalid Builder template part key"));
            }

            if let Some((_, min_loop, max_loop)) = LOOP_PARENT_CARDINALITY
                .iter()
                .find(|(id, _, _)| *id == node.block_id.as_str())
            {
                let loop_cnt = node
                    .children
                    .iter()
                    .filter(|c| c.block_id == "core/loop-item")
                    .count();
                if loop_cnt < *min_loop || loop_cnt > *max_loop {
                    return Err(BuilderError::Invalid(
                        "Invalid core/loop-item child cardinality for loop container",
                    ));
                }
            }

            self.fault.1 = "builder.invalid_child";
            let next_in_popup = in_popup || node.block_id == "core/popup";
            if node.block_id == "core/loop-item" {
                let mut child_loop_counters = LoopCounters::default();
                self.visit_nodes(
                    &node.children,
                    depth + 1,
                    Some(node.id.as_str()),
                    Some(schema),
                    None,
                    Some((&mut child_loop_counters, 1)),
                    next_in_popup,
                )?;
            } else {
                let next_loop = loop_scope.as_mut().map(|(lc, rd)| (&mut **lc, *rd + 1));
                self.visit_nodes(
                    &node.children,
                    depth + 1,
                    Some(node.id.as_str()),
                    Some(schema),
                    None,
                    next_loop,
                    next_in_popup,
                )?;
            }
        }
        Ok(())
    }
}

impl BuilderDocument {
    /// Clean-Slate V1 single-pass recursive validation against `catalog`, `ctx`, and `previous`.
    pub fn validate_for_save(
        &self,
        catalog: &RegistryCatalog<RegisteredBlockSchema>,
        ctx: &BuilderContextTarget,
        previous: Option<&BuilderDocument>,
    ) -> Result<(), BuilderError> {
        self.validate_for_save_with_html_policy(catalog, ctx, previous, false)
    }

    pub fn validate_for_save_with_html_policy(
        &self,
        catalog: &RegistryCatalog<RegisteredBlockSchema>,
        ctx: &BuilderContextTarget,
        previous: Option<&BuilderDocument>,
        allow_unfiltered_html: bool,
    ) -> Result<(), BuilderError> {
        self.validate_traced(
            catalog,
            ctx,
            previous,
            allow_unfiltered_html,
            &mut (0, "builder.invalid_body"),
        )
    }

    pub(super) fn validate_traced(
        &self,
        catalog: &RegistryCatalog<RegisteredBlockSchema>,
        ctx: &BuilderContextTarget,
        previous: Option<&BuilderDocument>,
        allow_unfiltered_html: bool,
        fault: &mut (usize, &'static str),
    ) -> Result<(), BuilderError> {
        if self.schema_version != BUILDER_SCHEMA_VERSION {
            return Err(BuilderError::Invalid(
                "Builder AST tiền-V1 (cấu trúc sections cũ hoặc schema_version != 1) không được hỗ trợ ở Clean-Slate V1.",
            ));
        }
        let mut prev_index = HashMap::new();
        if let Some(prev) = previous {
            index_previous_nodes_rec(&prev.blocks, None, &mut prev_index);
        }
        let mut walk = ValidationWalk {
            catalog,
            ctx,
            prev_index: &prev_index,
            allow_unfiltered_html,
            seen_ids: HashSet::new(),
            fault: *fault,
            node_count: 0,
            content_slots: 0,
            lists: 0,
            pattern_refs: 0,
        };
        if let Err(e) = walk.visit_nodes(&self.blocks, 1, None, None, None, None, false) {
            *fault = walk.fault;
            return Err(e);
        }
        *fault = (usize::MAX, "builder.invalid_context");
        super::product_context::check(&self.blocks, false, &mut [0; 2])?;
        self.to_json()?;
        Ok(())
    }
}
