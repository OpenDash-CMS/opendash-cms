use minijinja::machinery::ast::CallArg;
use minijinja::value::ValueKind;

use super::*;

pub(crate) fn extract_safe_default_filter<'a>(
    expr: &'a Expr<'a>,
    allow_empty: bool,
) -> Option<&'a Expr<'a>> {
    let Expr::Filter(f) = expr else {
        return None;
    };
    if !matches!(f.name, "default" | "d") {
        return None;
    }
    let inner = f.expr.as_ref()?;
    if f.args.is_empty() || f.args.len() > 2 {
        return None;
    }
    let CallArg::Pos(Expr::Const(c0)) = &f.args[0] else {
        return None;
    };
    let fallback = c0.value.as_str()?;
    let url_ok =
        (allow_empty && fallback.is_empty()) || validate_theme_option_url(fallback).is_ok();
    if !url_ok {
        return None;
    }
    if let Some(arg1) = f.args.get(1) {
        let CallArg::Pos(Expr::Const(c1)) = arg1 else {
            return None;
        };
        if c1.value.kind() != ValueKind::Bool {
            return None;
        }
    }
    Some(inner)
}

fn step_node_attrs<'a>(
    mut node: FieldTemplateNode,
    attrs: &[&'a str],
) -> (FieldTemplateNode, Vec<&'a str>) {
    let mut idx = 0;
    while idx < attrs.len() {
        match &node {
            FieldTemplateNode::Group(children) | FieldTemplateNode::EntryFieldsMap(children) => {
                if let Some(child) = children.get(attrs[idx]) {
                    node = child.clone();
                    idx += 1;
                } else {
                    break;
                }
            }
            _ => break,
        }
    }
    (node, attrs[idx..].to_vec())
}

pub(crate) fn resolve_expr_field_node<'a>(
    expr: &'a Expr<'a>,
    scopes: &UrlScopeStack,
    policy: &ThemeUrlPolicy,
) -> Option<(FieldTemplateNode, Vec<&'a str>)> {
    if let Some((root, attrs)) = extract_attr_chain(expr) {
        let lookup_root = if root == "theme_options" && !attrs.is_empty() {
            "options"
        } else {
            root
        };
        return resolve_field_node_and_tail(lookup_root, &attrs, scopes, policy)
            .map(|(node, tail)| (node.clone(), tail.to_vec()));
    }

    let mut cur = expr;
    let mut trailing = Vec::new();
    while let Expr::GetAttr(g) = cur {
        trailing.push(g.name);
        cur = &g.expr;
    }
    trailing.reverse();

    let Expr::Filter(f) = cur else {
        return None;
    };
    if !matches!(f.name, "first" | "last") || !f.args.is_empty() {
        return None;
    }
    let inner = f.expr.as_ref()?;
    let (inner_node, inner_tail) = resolve_expr_field_node(inner, scopes, policy)?;
    let elem = match (inner_node, inner_tail.as_slice()) {
        (FieldTemplateNode::Gallery, &[]) => FieldTemplateNode::Media,
        (FieldTemplateNode::EntryRef { multiple: true }, &[]) => {
            FieldTemplateNode::EntryRef { multiple: false }
        }
        (FieldTemplateNode::TermRef { multiple: true }, &[]) => {
            FieldTemplateNode::TermRef { multiple: false }
        }
        (FieldTemplateNode::Repeater(fields), &[]) => FieldTemplateNode::Group(fields),
        (FieldTemplateNode::TaxonomyTermsMap, &[_tax]) => {
            FieldTemplateNode::Group(super::part_block_scopes::public_term_fields_map())
        }
        _ => return None,
    };
    Some(step_node_attrs(elem, &trailing))
}

pub(crate) fn is_safe_length_filter(
    expr: &Expr<'_>,
    scopes: &UrlScopeStack,
    policy: &ThemeUrlPolicy,
) -> bool {
    let Expr::Filter(f) = expr else {
        return false;
    };
    if f.name != "length" || !f.args.is_empty() {
        return false;
    }
    let Some(inner) = f.expr.as_ref() else {
        return false;
    };
    if let Some((node, tail)) = resolve_expr_field_node(inner, scopes, policy) {
        if (matches!(
            node,
            FieldTemplateNode::Richtext | FieldTemplateNode::EntryFieldsMap(_)
        ) && !tail.is_empty())
            || (matches!(node, FieldTemplateNode::TaxonomyTermsMap) && tail.len() > 1)
        {
            return false;
        }
        if matches!(node, FieldTemplateNode::Richtext) {
            return false;
        }
        if tail.is_empty()
            || matches!(
                (&node, tail.as_slice()),
                (FieldTemplateNode::TaxonomyTermsMap, &[_])
            )
        {
            return true;
        }
        return !matches!(
            classify_node_and_tail(&node, &tail),
            Some(
                BlockSensitiveKind::Richtext
                    | BlockSensitiveKind::OpaqueScalar
                    | BlockSensitiveKind::ObjectOrNonScalar
            )
        );
    }
    if resolve_block_collection_source(inner, scopes, policy).is_some() {
        return true;
    }
    if let Some((root, _)) = extract_attr_chain(inner)
        && matches!(root, "options" | "site_options" | "theme_options")
    {
        return false;
    }
    !block_expr_touches_sensitive(inner, scopes, policy)
}

pub(crate) fn is_valid_block_url_expr(
    expr: &Expr<'_>,
    slot: UrlAttrSlot,
    scopes: &UrlScopeStack,
    policy: &ThemeUrlPolicy,
) -> bool {
    if extract_attr_chain(expr).is_some_and(|(root, _)| root == "theme_options") {
        return false;
    }
    if slot == UrlAttrSlot::FormAction {
        return extract_attr_chain(expr)
            .is_some_and(|(root, attrs)| root == "locale" && attrs.as_slice() == ["search_url"]);
    }
    let candidate = extract_safe_default_filter(expr, false).unwrap_or(expr);
    match classify_block_sensitive_expr(candidate, scopes, policy) {
        Some(BlockSensitiveKind::HrefUrl) => {
            matches!(slot, UrlAttrSlot::AnchorHref | UrlAttrSlot::Cite)
        }
        Some(BlockSensitiveKind::MediaUrl) => {
            matches!(slot, UrlAttrSlot::AnchorHref | UrlAttrSlot::SrcAndHref)
        }
        _ => false,
    }
}

pub(crate) fn resolve_block_collection_source(
    expr: &Expr<'_>,
    scopes: &UrlScopeStack,
    policy: &ThemeUrlPolicy,
) -> Option<UrlSourceKind> {
    if let Some((root, attrs)) = extract_attr_chain(expr) {
        if let Some((FieldTemplateNode::TaxonomyTermsMap, &[_tax])) =
            resolve_field_node_and_tail(root, &attrs, scopes, policy)
        {
            return Some(UrlSourceKind::FieldNode(FieldTemplateNode::Group(
                super::part_block_scopes::public_term_fields_map(),
            )));
        }
        if let Some((node, &[])) = resolve_field_node_and_tail(root, &attrs, scopes, policy) {
            return match node {
                FieldTemplateNode::Repeater(f) => Some(UrlSourceKind::FieldNode(
                    FieldTemplateNode::Group(f.clone()),
                )),
                FieldTemplateNode::Gallery => {
                    Some(UrlSourceKind::FieldNode(FieldTemplateNode::Media))
                }
                FieldTemplateNode::EntryRef { .. } => {
                    Some(UrlSourceKind::FieldNode(FieldTemplateNode::EntryRef {
                        multiple: false,
                    }))
                }
                FieldTemplateNode::TermRef { .. } => {
                    Some(UrlSourceKind::FieldNode(FieldTemplateNode::TermRef {
                        multiple: false,
                    }))
                }
                _ => None,
            };
        }
    }
    if let Some((_sub, attrs)) = resolve_menu_get_item_subscript(expr)
        && attrs.as_slice() == ["items"]
    {
        return Some(UrlSourceKind::TrustedLink);
    }
    if let Some(attrs) = resolve_menu_dot_chain(expr)
        && matches!(attrs.as_slice(), [_slot, "items"])
    {
        return Some(UrlSourceKind::TrustedLink);
    }
    if let Some(qkind) =
        super::block_query_helpers::parse_verified_block_query_call(expr, scopes, policy)
    {
        return match qkind {
            QueryResultKind::Products => Some(UrlSourceKind::TrustedProduct),
            QueryResultKind::Entries => Some(UrlSourceKind::TrustedEntry),
            QueryResultKind::Terms => Some(UrlSourceKind::TrustedTerm),
            QueryResultKind::EntryPage => None,
        };
    }
    if let Expr::Var(v) = expr {
        return match scopes.lookup(v.id) {
            Some(UrlSourceKind::TrustedQueryResult(QueryResultKind::Products)) => {
                Some(UrlSourceKind::TrustedProduct)
            }
            Some(UrlSourceKind::TrustedQueryResult(QueryResultKind::Entries)) => {
                Some(UrlSourceKind::TrustedEntry)
            }
            Some(UrlSourceKind::TrustedQueryResult(QueryResultKind::Terms)) => {
                Some(UrlSourceKind::TrustedTerm)
            }
            _ => None,
        };
    }
    if let Expr::GetAttr(g) = expr
        && g.name == "items"
        && let Expr::Var(v) = &g.expr
        && scopes.lookup(v.id)
            == Some(&UrlSourceKind::TrustedQueryResult(
                QueryResultKind::EntryPage,
            ))
    {
        return Some(UrlSourceKind::TrustedEntry);
    }
    if let Expr::GetAttr(g) = expr
        && g.name == "children"
        && let Expr::Var(v) = &g.expr
        && scopes.lookup(v.id) == Some(&UrlSourceKind::TrustedLink)
    {
        return Some(UrlSourceKind::TrustedLink);
    }
    None
}

pub(crate) fn walk_block_ast_sequence(
    children: &[Stmt<'_>],
    mut states: BTreeSet<ThemeHtmlState>,
    mut scopes: UrlScopeStack,
    policy: &ThemeUrlPolicy,
    walk_ctx: &mut BlockWalkContext,
) -> Result<(BTreeSet<ThemeHtmlState>, UrlScopeStack), &'static str> {
    for child in children {
        let (next_states, next_scopes) =
            walk_block_ast_stmt(child, states, scopes, policy, walk_ctx)?;
        states = next_states;
        scopes = next_scopes;
        if states.len() > MAX_THEME_WALKER_STATES {
            return Err("Too many HTML states in the block template.");
        }
    }
    Ok((states, scopes))
}
