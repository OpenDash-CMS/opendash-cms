use super::*;

pub(crate) struct BlockSchemaTemplateContext {
    pub(crate) policy: ThemeUrlPolicy,
    pub(crate) root_scopes: UrlScopeStack,
}

impl BlockSchemaTemplateContext {
    pub(crate) fn from_schema(schema: &opendash_core::block_schema::BlockSchema) -> Self {
        Self::from_schema_with_children(schema, schema.supports_children)
    }

    pub(crate) fn from_schema_with_children(
        schema: &opendash_core::block_schema::BlockSchema,
        supports_children: bool,
    ) -> Self {
        Self::from_schema_with_children_and_policy(schema, supports_children, None)
    }

    pub(crate) fn from_schema_with_children_and_policy(
        schema: &opendash_core::block_schema::BlockSchema,
        supports_children: bool,
        theme_policy: Option<&ThemeUrlPolicy>,
    ) -> Self {
        let policy = theme_policy
            .cloned()
            .unwrap_or_else(|| ThemeUrlPolicy::from_option_specs(&[], BTreeSet::new()));
        let mut root = BTreeMap::new();
        for field in &schema.fields {
            if let Some(node) = field_template_node_from_spec(field) {
                root.insert(field.key.clone(), Some(UrlSourceKind::FieldNode(node)));
            }
        }
        extend_part_block_scopes(&mut root, schema, &policy.entry_field_nodes);
        let parent_ctx_node = FieldTemplateNode::Group(BTreeMap::from([
            ("parent_id".to_owned(), FieldTemplateNode::Scalar),
            ("parent_block_id".to_owned(), FieldTemplateNode::Scalar),
            ("index".to_owned(), FieldTemplateNode::Scalar),
            ("sibling_count".to_owned(), FieldTemplateNode::Scalar),
            ("parent_props".to_owned(), FieldTemplateNode::ScalarMap),
        ]));
        root.insert(
            "parent_ctx".to_owned(),
            Some(UrlSourceKind::FieldNode(parent_ctx_node)),
        );
        if supports_children {
            let children_meta_node = FieldTemplateNode::Repeater(BTreeMap::from([
                ("id".to_owned(), FieldTemplateNode::Scalar),
                ("block_id".to_owned(), FieldTemplateNode::Scalar),
                ("index".to_owned(), FieldTemplateNode::Scalar),
                ("title".to_owned(), FieldTemplateNode::Scalar),
                ("icon".to_owned(), FieldTemplateNode::Icon),
                ("open_by_default".to_owned(), FieldTemplateNode::Scalar),
            ]));
            root.insert(
                "children_meta".to_owned(),
                Some(UrlSourceKind::FieldNode(children_meta_node)),
            );
        }
        Self {
            policy,
            root_scopes: UrlScopeStack::from_root_map(root),
        }
    }
}

pub(crate) fn is_protected_block_binding(id: &str, scopes: &UrlScopeStack) -> bool {
    if is_forbidden_block_shadow_name(id) {
        return true;
    }
    match scopes.lookup(id) {
        None => false,
        Some(UrlSourceKind::FieldNode(FieldTemplateNode::Scalar)) => false,
        Some(_) => true,
    }
}

pub(crate) fn classify_node_and_tail(
    node: &FieldTemplateNode,
    tail: &[&str],
) -> Option<BlockSensitiveKind> {
    match (node, tail) {
        (FieldTemplateNode::Scalar, &[]) => None,
        (FieldTemplateNode::Scalar, &["classes" | "css" | "top" | "right" | "bottom" | "left"]) => {
            None
        }
        (FieldTemplateNode::Scalar, _) => Some(BlockSensitiveKind::ObjectOrNonScalar),
        (FieldTemplateNode::ScalarMap, &[_key]) => None,
        (FieldTemplateNode::ScalarMap, _) => Some(BlockSensitiveKind::ObjectOrNonScalar),
        (FieldTemplateNode::Icon, &["name"]) => None,
        (FieldTemplateNode::Icon, _) => Some(BlockSensitiveKind::ObjectOrNonScalar),
        (FieldTemplateNode::Richtext, &[]) => Some(BlockSensitiveKind::Richtext),
        (FieldTemplateNode::Richtext, _) => Some(BlockSensitiveKind::ObjectOrNonScalar),
        (FieldTemplateNode::Url, &[]) => Some(BlockSensitiveKind::HrefUrl),
        (FieldTemplateNode::MediaUrl, &[]) => Some(BlockSensitiveKind::MediaUrl),
        (FieldTemplateNode::Url | FieldTemplateNode::MediaUrl, _) => {
            Some(BlockSensitiveKind::ObjectOrNonScalar)
        }
        (FieldTemplateNode::Link, &["url"]) => Some(BlockSensitiveKind::HrefUrl),
        (FieldTemplateNode::Link, &["label" | "target" | "rel" | "new_tab" | "nofollow"]) => None,
        (FieldTemplateNode::Link, _) => Some(BlockSensitiveKind::ObjectOrNonScalar),
        (FieldTemplateNode::Media, &["url" | "thumbnail_url"]) => {
            Some(BlockSensitiveKind::MediaUrl)
        }
        (FieldTemplateNode::Media, &["id" | "alt" | "width" | "height" | "kind" | "version"]) => {
            None
        }
        (FieldTemplateNode::Media, _) => Some(BlockSensitiveKind::ObjectOrNonScalar),
        (FieldTemplateNode::EntryFieldsMap(_), &[_]) => Some(BlockSensitiveKind::OpaqueScalar),
        (
            FieldTemplateNode::EntryFieldsMap(_)
            | FieldTemplateNode::Gallery
            | FieldTemplateNode::TaxonomyTermsMap
            | FieldTemplateNode::Group(_)
            | FieldTemplateNode::Repeater(_),
            _,
        ) => Some(BlockSensitiveKind::ObjectOrNonScalar),
        (FieldTemplateNode::EntryRef { multiple: false }, &["url"]) => {
            Some(BlockSensitiveKind::HrefUrl)
        }
        (FieldTemplateNode::EntryRef { multiple: false }, &["cover_url"]) => {
            Some(BlockSensitiveKind::MediaUrl)
        }
        (
            FieldTemplateNode::EntryRef { multiple: false },
            &["id" | "type_key" | "title" | "slug" | "excerpt"],
        ) => None,
        (FieldTemplateNode::EntryRef { .. }, _) => Some(BlockSensitiveKind::ObjectOrNonScalar),
        (FieldTemplateNode::TermRef { multiple: false }, &["url"]) => {
            Some(BlockSensitiveKind::HrefUrl)
        }
        (
            FieldTemplateNode::TermRef { multiple: false },
            &["featured_image", "url" | "thumbnail_url"],
        ) => Some(BlockSensitiveKind::MediaUrl),
        (
            FieldTemplateNode::TermRef { multiple: false },
            &[
                "featured_image",
                "id" | "alt" | "width" | "height" | "kind" | "version",
            ],
        ) => None,
        (
            FieldTemplateNode::TermRef { multiple: false },
            &["id" | "kind" | "name" | "slug" | "description"],
        ) => None,
        (FieldTemplateNode::TermRef { .. }, _) => Some(BlockSensitiveKind::ObjectOrNonScalar),
    }
}

pub(crate) fn classify_block_sensitive_expr(
    expr: &Expr<'_>,
    scopes: &UrlScopeStack,
    policy: &ThemeUrlPolicy,
) -> Option<BlockSensitiveKind> {
    if is_safe_length_filter(expr, scopes, policy) {
        return None;
    }
    if let Some((_sub, attrs)) = resolve_menu_get_item_subscript(expr) {
        return match attrs.as_slice() {
            ["title" | "menu_key" | "menu_id"] => None,
            _ => Some(BlockSensitiveKind::ObjectOrNonScalar),
        };
    }
    if let Some(attrs) = resolve_menu_dot_chain(expr) {
        return match attrs.as_slice() {
            [_slot, "title" | "menu_key" | "menu_id"] => None,
            _ => Some(BlockSensitiveKind::ObjectOrNonScalar),
        };
    }
    if let Some((root, attrs)) = extract_attr_chain(expr) {
        if attrs.is_empty()
            && matches!(root, "options" | "site_options" | "menus" | "theme_options")
        {
            return Some(BlockSensitiveKind::ObjectOrNonScalar);
        }
        if matches!(root, "options" | "site_options" | "theme_options") {
            let lookup = if root == "theme_options" {
                "options"
            } else {
                root
            };
            return match resolve_field_node_and_tail(lookup, &attrs, scopes, policy) {
                Some((node, tail)) => classify_node_and_tail(node, tail),
                None => Some(BlockSensitiveKind::ObjectOrNonScalar),
            };
        }
        if let Some(UrlSourceKind::TrustedLink) = scopes.lookup(root) {
            return classify_trusted_link_tail(&attrs);
        }
        if let Some((node, tail)) = resolve_field_node_and_tail(root, &attrs, scopes, policy) {
            return classify_node_and_tail(node, tail);
        }
        if let Some(kind) = scopes.lookup(root)
            && let Some(sensitive) =
                super::block_query_helpers::classify_trusted_query_root(kind, &attrs, policy)
        {
            return sensitive;
        }
        if scopes.lookup(root).is_some() {
            return Some(BlockSensitiveKind::ObjectOrNonScalar);
        }
    } else if let Some((node, tail)) = resolve_expr_field_node(expr, scopes, policy) {
        return classify_node_and_tail(&node, &tail);
    } else if let Expr::Call(call) = expr
        && super::block_query_helpers::query_call_result_kind(call).is_some()
    {
        return Some(BlockSensitiveKind::ObjectOrNonScalar);
    }
    None
}

pub(crate) fn block_expr_touches_sensitive(
    expr: &Expr<'_>,
    scopes: &UrlScopeStack,
    policy: &ThemeUrlPolicy,
) -> bool {
    if is_safe_length_filter(expr, scopes, policy) {
        return false;
    }
    if let Some(attrs) = resolve_menu_dot_chain(expr) {
        return !matches!(attrs.as_slice(), [_slot, "title" | "menu_key" | "menu_id"]);
    }
    if let Some((subscript, attrs)) = resolve_menu_get_item_subscript(expr) {
        return block_expr_touches_sensitive(subscript, scopes, policy)
            || !matches!(attrs.as_slice(), ["title" | "menu_key" | "menu_id"]);
    }
    if let Some((root, attrs)) = extract_attr_chain(expr) {
        if matches!(root, "options" | "site_options" | "theme_options") {
            if attrs.is_empty() {
                return true;
            }
            let lookup = if root == "theme_options" {
                "options"
            } else {
                root
            };
            return match resolve_field_node_and_tail(lookup, &attrs, scopes, policy) {
                Some((node, tail)) => classify_node_and_tail(node, tail).is_some(),
                None => true,
            };
        }
        if root == "menus" {
            return true;
        }
        if let Some(UrlSourceKind::TrustedLink) = scopes.lookup(root) {
            return classify_trusted_link_tail(&attrs).is_some();
        }
        if let Some((node, tail)) = resolve_field_node_and_tail(root, &attrs, scopes, policy) {
            return classify_node_and_tail(node, tail).is_some();
        }
        if let Some(kind) = scopes.lookup(root)
            && let Some(sensitive) =
                super::block_query_helpers::classify_trusted_query_root(kind, &attrs, policy)
        {
            return sensitive.is_some();
        }
        if scopes.lookup(root).is_some() {
            return true;
        }
    } else if (matches!(expr, Expr::GetAttr(_))
        || matches!(expr, Expr::Filter(f) if matches!(f.name, "first" | "last") && f.args.is_empty()))
        && let Some((node, tail)) = resolve_expr_field_node(expr, scopes, policy)
    {
        return classify_node_and_tail(&node, &tail).is_some();
    }
    if classify_block_sensitive_expr(expr, scopes, policy).is_some() {
        return true;
    }
    match expr {
        Expr::Var(_) | Expr::Const(_) => false,
        Expr::Slice(s) => {
            block_expr_touches_sensitive(&s.expr, scopes, policy)
                || s.start
                    .as_ref()
                    .is_some_and(|e| block_expr_touches_sensitive(e, scopes, policy))
                || s.stop
                    .as_ref()
                    .is_some_and(|e| block_expr_touches_sensitive(e, scopes, policy))
                || s.step
                    .as_ref()
                    .is_some_and(|e| block_expr_touches_sensitive(e, scopes, policy))
        }
        Expr::UnaryOp(u) => block_expr_touches_sensitive(&u.expr, scopes, policy),
        Expr::BinOp(b) => {
            block_expr_touches_sensitive(&b.left, scopes, policy)
                || block_expr_touches_sensitive(&b.right, scopes, policy)
        }
        Expr::Compare(c) => {
            block_expr_touches_sensitive(&c.expr, scopes, policy)
                || c.ops
                    .iter()
                    .any(|op| block_expr_touches_sensitive(&op.expr, scopes, policy))
        }
        Expr::IfExpr(i) => {
            block_expr_touches_sensitive(&i.test_expr, scopes, policy)
                || block_expr_touches_sensitive(&i.true_expr, scopes, policy)
                || i.false_expr
                    .as_ref()
                    .is_some_and(|e| block_expr_touches_sensitive(e, scopes, policy))
        }
        Expr::GetAttr(g) => block_expr_touches_sensitive(&g.expr, scopes, policy),
        Expr::GetItem(g) => {
            block_expr_touches_sensitive(&g.expr, scopes, policy)
                || block_expr_touches_sensitive(&g.subscript_expr, scopes, policy)
        }
        Expr::List(l) => l
            .items
            .iter()
            .any(|e| block_expr_touches_sensitive(e, scopes, policy)),
        Expr::Tuple(t) => t
            .items
            .iter()
            .any(|e| block_expr_touches_sensitive(e, scopes, policy)),
        Expr::Map(m) => {
            m.keys
                .iter()
                .any(|e| block_expr_touches_sensitive(e, scopes, policy))
                || m.values
                    .iter()
                    .any(|e| block_expr_touches_sensitive(e, scopes, policy))
        }
        Expr::Filter(f) => {
            f.expr
                .as_ref()
                .is_some_and(|e| block_expr_touches_sensitive(e, scopes, policy))
                || f.args
                    .iter()
                    .any(|arg| block_call_arg_touches_sensitive(arg, scopes, policy))
        }
        Expr::Test(t) => {
            block_expr_touches_sensitive(&t.expr, scopes, policy)
                || t.args
                    .iter()
                    .any(|arg| block_call_arg_touches_sensitive(arg, scopes, policy))
        }
        Expr::Call(call) => {
            block_expr_touches_sensitive(&call.expr, scopes, policy)
                || call
                    .args
                    .iter()
                    .any(|arg| block_call_arg_touches_sensitive(arg, scopes, policy))
        }
    }
}

pub(crate) fn block_call_arg_touches_sensitive(
    arg: &minijinja::machinery::ast::CallArg<'_>,
    scopes: &UrlScopeStack,
    policy: &ThemeUrlPolicy,
) -> bool {
    match arg {
        minijinja::machinery::ast::CallArg::Pos(e)
        | minijinja::machinery::ast::CallArg::Kwarg(_, e)
        | minijinja::machinery::ast::CallArg::PosSplat(e)
        | minijinja::machinery::ast::CallArg::KwargSplat(e) => {
            block_expr_touches_sensitive(e, scopes, policy)
        }
    }
}

pub(crate) fn block_stmt_touches_sensitive(
    stmt: &Stmt<'_>,
    scopes: &UrlScopeStack,
    policy: &ThemeUrlPolicy,
) -> bool {
    match stmt {
        Stmt::Template(t) => t
            .children
            .iter()
            .any(|c| block_stmt_touches_sensitive(c, scopes, policy)),
        Stmt::EmitRaw(_) => false,
        Stmt::EmitExpr(e) => block_expr_touches_sensitive(&e.expr, scopes, policy),
        Stmt::IfCond(i) => {
            block_expr_touches_sensitive(&i.expr, scopes, policy)
                || i.true_body
                    .iter()
                    .any(|c| block_stmt_touches_sensitive(c, scopes, policy))
                || i.false_body
                    .iter()
                    .any(|c| block_stmt_touches_sensitive(c, scopes, policy))
        }
        Stmt::ForLoop(f) => {
            block_expr_touches_sensitive(&f.iter, scopes, policy)
                || f.body
                    .iter()
                    .any(|c| block_stmt_touches_sensitive(c, scopes, policy))
                || f.else_body
                    .iter()
                    .any(|c| block_stmt_touches_sensitive(c, scopes, policy))
        }
        Stmt::Set(s) => {
            block_expr_touches_sensitive(&s.target, scopes, policy)
                || block_expr_touches_sensitive(&s.expr, scopes, policy)
        }
        Stmt::SetBlock(sb) => {
            block_expr_touches_sensitive(&sb.target, scopes, policy)
                || sb
                    .body
                    .iter()
                    .any(|c| block_stmt_touches_sensitive(c, scopes, policy))
        }
        Stmt::WithBlock(w) => {
            w.assignments.iter().any(|(k, v)| {
                block_expr_touches_sensitive(k, scopes, policy)
                    || block_expr_touches_sensitive(v, scopes, policy)
            }) || w
                .body
                .iter()
                .any(|c| block_stmt_touches_sensitive(c, scopes, policy))
        }
        _ => true,
    }
}

pub(crate) fn check_block_expr_restrictions(
    expr: &Expr<'_>,
    scopes: &UrlScopeStack,
    policy: &ThemeUrlPolicy,
) -> Result<(), &'static str> {
    validate_expr(expr)?;
    match expr {
        Expr::Var(v) => {
            if v.id == "children_html" {
                return Err(
                    "children_html may only be output directly as bare {{ children_html }} in the Container body.",
                );
            }
            Ok(())
        }
        Expr::Const(_) => Ok(()),
        Expr::GetItem(g) => {
            let is_menus_lookup = matches!(&g.expr, Expr::Var(v) if v.id == "menus");
            if !is_menus_lookup && block_expr_touches_sensitive(&g.expr, scopes, policy) {
                return Err(
                    "Strict template policy forbids GetItem ([...]) access on sensitive variables in block templates.",
                );
            }
            check_block_expr_restrictions(&g.subscript_expr, scopes, policy)?;
            if block_expr_touches_sensitive(&g.subscript_expr, scopes, policy) {
                return Err("The [...] lookup key must be a safe scalar expression.");
            }
            Ok(())
        }
        Expr::Filter(f) => {
            if f.name == "safe" {
                return Err("Strict template policy forbids the `safe` filter in block templates.");
            }
            let safe_length = is_safe_length_filter(expr, scopes, policy);
            let safe_first_last = matches!(f.name, "first" | "last")
                && f.args.is_empty()
                && resolve_expr_field_node(expr, scopes, policy).is_some();
            let default_url_ok = extract_safe_default_filter(expr, true).is_some_and(|e| {
                matches!(
                    classify_block_sensitive_expr(e, scopes, policy),
                    Some(BlockSensitiveKind::MediaUrl | BlockSensitiveKind::HrefUrl)
                )
            });
            if (!safe_length
                && !safe_first_last
                && !default_url_ok
                && f.expr
                    .as_ref()
                    .is_some_and(|e| block_expr_touches_sensitive(e, scopes, policy)))
                || f.args
                    .iter()
                    .any(|arg| block_call_arg_touches_sensitive(arg, scopes, policy))
            {
                return Err(
                    "Chính sách template chặt cấm áp dụng filter lên biến richtext/url/media/repeater.",
                );
            }
            if let Some(e) = &f.expr {
                check_block_expr_restrictions(e, scopes, policy)?;
            }
            for arg in &f.args {
                check_block_call_arg_restrictions(arg, scopes, policy)?;
            }
            Ok(())
        }
        Expr::Slice(s) => {
            if block_expr_touches_sensitive(&s.expr, scopes, policy) {
                return Err("Chính sách template chặt cấm cắt lát (slice) trên biến nhạy cảm.");
            }
            check_block_expr_restrictions(&s.expr, scopes, policy)?;
            if let Some(start) = &s.start {
                check_block_expr_restrictions(start, scopes, policy)?;
            }
            if let Some(stop) = &s.stop {
                check_block_expr_restrictions(stop, scopes, policy)?;
            }
            if let Some(step) = &s.step {
                check_block_expr_restrictions(step, scopes, policy)?;
            }
            Ok(())
        }
        Expr::UnaryOp(u) => check_block_expr_restrictions(&u.expr, scopes, policy),
        Expr::BinOp(b) => {
            check_block_expr_restrictions(&b.left, scopes, policy)?;
            check_block_expr_restrictions(&b.right, scopes, policy)
        }
        Expr::Compare(c) => {
            check_block_expr_restrictions(&c.expr, scopes, policy)?;
            for op in &c.ops {
                check_block_expr_restrictions(&op.expr, scopes, policy)?;
            }
            Ok(())
        }
        Expr::IfExpr(i) => {
            check_block_expr_restrictions(&i.test_expr, scopes, policy)?;
            check_block_expr_restrictions(&i.true_expr, scopes, policy)?;
            if let Some(f) = &i.false_expr {
                check_block_expr_restrictions(f, scopes, policy)?;
            }
            Ok(())
        }
        Expr::GetAttr(g) => check_block_expr_restrictions(&g.expr, scopes, policy),
        Expr::List(l) => {
            for item in &l.items {
                check_block_expr_restrictions(item, scopes, policy)?;
            }
            Ok(())
        }
        Expr::Tuple(t) => {
            for item in &t.items {
                check_block_expr_restrictions(item, scopes, policy)?;
            }
            Ok(())
        }
        Expr::Map(m) => {
            for (k, v) in m.keys.iter().zip(m.values.iter()) {
                check_block_expr_restrictions(k, scopes, policy)?;
                check_block_expr_restrictions(v, scopes, policy)?;
            }
            Ok(())
        }
        Expr::Test(t) => {
            check_block_expr_restrictions(&t.expr, scopes, policy)?;
            for arg in &t.args {
                check_block_call_arg_restrictions(arg, scopes, policy)?;
            }
            Ok(())
        }
        Expr::Call(c) => super::trusted_block_env::check_block_call_restrictions(c, scopes, policy),
    }
}

pub(crate) fn check_block_call_arg_restrictions(
    arg: &minijinja::machinery::ast::CallArg<'_>,
    scopes: &UrlScopeStack,
    policy: &ThemeUrlPolicy,
) -> Result<(), &'static str> {
    use minijinja::machinery::ast::CallArg;
    match arg {
        CallArg::Pos(e) | CallArg::Kwarg(_, e) | CallArg::PosSplat(e) | CallArg::KwargSplat(e) => {
            check_block_expr_restrictions(e, scopes, policy)
        }
    }
}
