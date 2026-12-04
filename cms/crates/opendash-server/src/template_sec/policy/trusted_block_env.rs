//! Trusted MiniJinja environment and AST helper utilities for declarative `block.json` templates.
//! Mirrors trusted theme filters and lenient undefined handling while strictly omitting `| safe`
//! so Editor-supplied `hydrated_props` can never bypass HTML autoescaping.

use super::*;

pub fn trusted_block_environment_core() -> Environment<'static> {
    super::trusted_env::trusted_environment_base(false)
}

pub(super) fn is_block_style_media_expr(
    expr: &Expr<'_>,
    scopes: &UrlScopeStack,
    policy: &ThemeUrlPolicy,
) -> bool {
    let target = match expr {
        Expr::Filter(f) if f.name == "default" => f.expr.as_ref(),
        other => Some(other),
    };
    target.is_some_and(|e| {
        matches!(
            classify_block_sensitive_expr(e, scopes, policy),
            Some(BlockSensitiveKind::MediaUrl)
        )
    })
}

pub(super) fn walk_block_macro<'a>(
    body: &[Stmt<'a>],
    states: BTreeSet<ThemeHtmlState>,
    scopes: UrlScopeStack,
    policy: &ThemeUrlPolicy,
    walk_ctx: &mut BlockWalkContext,
) -> Result<(BTreeSet<ThemeHtmlState>, UrlScopeStack), &'static str> {
    let prev_forbid = walk_ctx.forbid_children_html;
    walk_ctx.forbid_children_html = true;
    let res = walk_block_ast_sequence(
        body,
        BTreeSet::from([ThemeHtmlState::with_depths(
            ThemeHtmlState::Body,
            true,
            HtmlDepths::default(),
        )]),
        scopes.clone(),
        policy,
        walk_ctx,
    );
    walk_ctx.forbid_children_html = prev_forbid;
    res?;
    Ok((states, scopes))
}

pub(super) fn walk_block_call_block<'a>(
    body: &[Stmt<'a>],
    states: BTreeSet<ThemeHtmlState>,
    scopes: UrlScopeStack,
    policy: &ThemeUrlPolicy,
    walk_ctx: &mut BlockWalkContext,
) -> Result<(BTreeSet<ThemeHtmlState>, UrlScopeStack), &'static str> {
    let prev_forbid = walk_ctx.forbid_children_html;
    walk_ctx.forbid_children_html = true;
    let res = walk_block_ast_sequence(body, states, scopes, policy, walk_ctx);
    walk_ctx.forbid_children_html = prev_forbid;
    res
}

pub(super) fn check_block_call_restrictions(
    call: &minijinja::machinery::ast::Call<'_>,
    scopes: &UrlScopeStack,
    policy: &ThemeUrlPolicy,
) -> Result<(), &'static str> {
    if matches!(
        &call.expr,
        Expr::Var(v) if matches!(v.id, "od_icon" | "od_image" | "od_hook" | "od_part" | "od_content")
    ) {
        return Err("Internal functions are not allowed in block template expressions.");
    }
    if matches!(
        &call.expr,
        Expr::Var(v) if matches!(v.id, "__" | "_x" | "_n")
    ) {
        return validate_l10n_call(call);
    }
    check_block_expr_restrictions(&call.expr, scopes, policy)?;
    for arg in &call.args {
        check_block_call_arg_restrictions(arg, scopes, policy)?;
    }
    Ok(())
}
