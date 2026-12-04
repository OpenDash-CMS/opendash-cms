use super::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum BlockSensitiveKind {
    Richtext,
    HrefUrl,
    MediaUrl,
    OpaqueScalar,
    ObjectOrNonScalar,
}

pub(super) fn resolve_menu_get_item_subscript<'a>(
    expr: &'a Expr<'a>,
) -> Option<(&'a Expr<'a>, Vec<&'a str>)> {
    let mut attrs = Vec::new();
    let mut cur = expr;
    while let Expr::GetAttr(g) = cur {
        attrs.push(g.name);
        cur = &g.expr;
    }
    let Expr::GetItem(gi) = cur else {
        return None;
    };
    let Expr::Var(v) = &gi.expr else {
        return None;
    };
    if v.id != "menus" {
        return None;
    }
    attrs.reverse();
    Some((&gi.subscript_expr, attrs))
}

pub(super) fn resolve_menu_dot_chain<'a>(expr: &'a Expr<'a>) -> Option<Vec<&'a str>> {
    let (root, attrs) = extract_attr_chain(expr)?;
    if root != "menus" || attrs.is_empty() {
        return None;
    }
    Some(attrs)
}

pub(super) fn classify_trusted_link_tail(tail: &[&str]) -> Option<BlockSensitiveKind> {
    match tail {
        ["url"] => Some(BlockSensitiveKind::HrefUrl),
        ["label" | "id" | "is_active" | "is_ancestor" | "is_external" | "depth"] => None,
        _ => Some(BlockSensitiveKind::ObjectOrNonScalar),
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct BlockWalkContext {
    pub(crate) supports_children: bool,
    pub(crate) forbid_children_html: bool,
    pub(crate) children_html_count: usize,
    pub(crate) forbid_od_hook: bool,
    pub(crate) forbid_trusted_markup: bool,
}

/// Validates a declarative `block.json` v1 `render.html` template using the unified
/// `ThemeHtmlState` + MiniJinja AST + `UrlScopeStack` checker.
pub fn validate_block_template_csec(
    block_id: &str,
    source: &str,
    schema: &opendash_core::block_schema::BlockSchema,
) -> Result<(), &'static str> {
    validate_block_template_csec_with_children(block_id, source, schema, schema.supports_children)
}

pub fn validate_block_template_csec_with_children(
    block_id: &str,
    source: &str,
    schema: &opendash_core::block_schema::BlockSchema,
    supports_children: bool,
) -> Result<(), &'static str> {
    validate_block_template_csec_with_policy(block_id, source, schema, supports_children, None)
}

pub fn validate_block_template_csec_with_policy(
    block_id: &str,
    source: &str,
    schema: &opendash_core::block_schema::BlockSchema,
    supports_children: bool,
    theme_policy: Option<&ThemeUrlPolicy>,
) -> Result<(), &'static str> {
    use minijinja::{machinery::parse, syntax::SyntaxConfig};
    use std::collections::BTreeSet;

    if source.trim().is_empty() {
        return Err("Template block không được để trống.");
    }
    if source.len() > MAX_RENDERED_HTML_BYTES {
        return Err("Template block vượt giới hạn 512 KiB.");
    }
    if source.contains(BLOCK_RICHTEXT_NONCE_PREFIX)
        || source.contains(BLOCK_CHILDREN_NONCE_PREFIX)
        || source.contains(CONTENT_SLOT_TOKEN)
        || source.contains(PREVIEW_PART_NONCE_PREFIX)
        || source.contains(ICON_NONCE_PREFIX)
        || source.contains(IMAGE_NONCE_PREFIX)
        || source.contains(HOOK_NONCE_PREFIX)
    {
        return Err("Template block chứa chuỗi nonce nội bộ bị cấm.");
    }

    let ctx = BlockSchemaTemplateContext::from_schema_with_children_and_policy(
        schema,
        supports_children,
        theme_policy,
    );
    let ast = parse(source, block_id, SyntaxConfig::default())
        .map_err(|_| "Cú pháp MiniJinja của template block không hợp lệ.")?;
    validate_stmt_with_icons_ext(&ast, true, true, false)?;

    let mut walk_ctx = BlockWalkContext {
        supports_children,
        forbid_od_hook: false,
        forbid_trusted_markup: false,
        ..BlockWalkContext::default()
    };
    let (final_states, _) = walk_block_ast_stmt(
        &ast,
        BTreeSet::from([ThemeHtmlState::with_depths(
            ThemeHtmlState::Body,
            true,
            HtmlDepths::default(),
        )]),
        ctx.root_scopes,
        &ctx.policy,
        &mut walk_ctx,
    )?;
    if final_states
        .iter()
        .any(|s| s.inner() != &ThemeHtmlState::Body || s.has_open_depths())
    {
        return Err(
            "Block template must end in the HTML body state (all tags/comments/svg closed).",
        );
    }

    let mut env = trusted_block_environment_core();
    env.add_template(block_id, source)
        .map_err(|_| "Không thể biên dịch template block trong môi trường C-SEC.")?;
    Ok(())
}
