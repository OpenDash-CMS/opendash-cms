use minijinja::machinery::ast::CallArg;

use super::*;

pub(crate) fn is_query_safe_field_node(node: &FieldTemplateNode) -> bool {
    matches!(
        node,
        FieldTemplateNode::Scalar
            | FieldTemplateNode::EntryRef { .. }
            | FieldTemplateNode::TermRef { .. }
    )
}

pub(crate) fn query_call_result_kind(
    call: &minijinja::machinery::ast::Call<'_>,
) -> Option<QueryResultKind> {
    let Expr::Var(v) = &call.expr else {
        return None;
    };
    match v.id {
        "od_products" => Some(QueryResultKind::Products),
        "od_query" => Some(QueryResultKind::Entries),
        "od_query_page" => Some(QueryResultKind::EntryPage),
        "od_terms" => Some(QueryResultKind::Terms),
        _ => None,
    }
}

fn check_query_arg_expr(
    expr: &Expr<'_>,
    scopes: &UrlScopeStack,
    policy: &ThemeUrlPolicy,
) -> Result<(), &'static str> {
    check_block_expr_restrictions(expr, scopes, policy)?;
    if let Some((node, tail)) = resolve_expr_field_node(expr, scopes, policy)
        && tail.is_empty()
    {
        return match &node {
            FieldTemplateNode::Group(children)
                if children.values().all(is_query_safe_field_node) =>
            {
                Ok(())
            }
            other if is_query_safe_field_node(other) => Ok(()),
            _ => Err(
                "Strict template policy rejects passing non-query-safe field objects into query helpers.",
            ),
        };
    }
    if block_expr_touches_sensitive(expr, scopes, policy) {
        return Err(
            "Strict template policy rejects passing sensitive variables into query helpers.",
        );
    }
    Ok(())
}

pub(crate) fn validate_block_query_call(
    call: &minijinja::machinery::ast::Call<'_>,
    scopes: &UrlScopeStack,
    policy: &ThemeUrlPolicy,
) -> Result<Option<QueryResultKind>, &'static str> {
    let Some(kind) = query_call_result_kind(call) else {
        return Ok(None);
    };
    for arg in &call.args {
        let arg_expr = match arg {
            CallArg::Pos(e)
            | CallArg::Kwarg(_, e)
            | CallArg::PosSplat(e)
            | CallArg::KwargSplat(e) => e,
        };
        check_query_arg_expr(arg_expr, scopes, policy)?;
    }
    Ok(Some(kind))
}

pub(crate) fn parse_verified_block_query_call(
    expr: &Expr<'_>,
    scopes: &UrlScopeStack,
    policy: &ThemeUrlPolicy,
) -> Option<QueryResultKind> {
    let Expr::Call(call) = expr else {
        return None;
    };
    validate_block_query_call(call, scopes, policy)
        .ok()
        .flatten()
}

pub(crate) fn classify_trusted_query_root(
    kind: &UrlSourceKind,
    attrs: &[&str],
    policy: &ThemeUrlPolicy,
) -> Option<Option<BlockSensitiveKind>> {
    match kind {
        UrlSourceKind::TrustedQueryResult(qkind) => match (qkind, attrs) {
            (
                QueryResultKind::EntryPage,
                ["page" | "per_page" | "total" | "total_pages" | "has_prev" | "has_next"],
            ) => Some(None),
            _ => Some(Some(BlockSensitiveKind::ObjectOrNonScalar)),
        },
        UrlSourceKind::TrustedProduct => Some(match attrs {
            ["url"] => Some(BlockSensitiveKind::HrefUrl),
            ["thumbnail_url"] => Some(BlockSensitiveKind::MediaUrl),
            [
                "id"
                | "entry_id"
                | "slug"
                | "title"
                | "excerpt"
                | "sku"
                | "product_kind"
                | "price_minor"
                | "price_min_minor"
                | "price_max_minor"
                | "compare_at_minor"
                | "compare_at_min_minor"
                | "price_formatted"
                | "compare_at_formatted"
                | "discount_percent"
                | "in_stock"
                | "on_sale"
                | "total_stock"
                | "sales_count"
                | "variant_count"
                | "default_variant_id"
                | "rating_avg"
                | "review_count",
            ] => None,
            _ => Some(BlockSensitiveKind::ObjectOrNonScalar),
        }),
        UrlSourceKind::TrustedEntry => Some(match attrs {
            ["url"] | ["primary_category", "url"] => Some(BlockSensitiveKind::HrefUrl),
            ["cover_url"] => Some(BlockSensitiveKind::MediaUrl),
            [
                "id"
                | "slug"
                | "title"
                | "type_key"
                | "excerpt"
                | "published_at"
                | "author_name"
                | "reading_time_minutes",
            ]
            | ["primary_category", "name"]
            | ["author", "username"] => None,
            ["fields", k, rest @ ..] => match policy.entry_field_nodes.get(*k) {
                Some(node) => classify_node_and_tail(node, rest),
                None if rest.is_empty() => Some(BlockSensitiveKind::OpaqueScalar),
                None => Some(BlockSensitiveKind::ObjectOrNonScalar),
            },
            _ => Some(BlockSensitiveKind::ObjectOrNonScalar),
        }),
        UrlSourceKind::TrustedTerm => Some(match attrs {
            ["url"] => Some(BlockSensitiveKind::HrefUrl),
            ["featured_image", "url" | "thumbnail_url"] => Some(BlockSensitiveKind::MediaUrl),
            [
                "featured_image",
                "id" | "alt" | "width" | "height" | "kind" | "version",
            ]
            | ["id" | "kind" | "name" | "slug" | "description" | "count" | "product_count"] => None,
            ["fields", k, rest @ ..] => match policy.taxonomy_term_nodes.get(*k) {
                Some(node) => classify_node_and_tail(node, rest),
                None if rest.is_empty() => Some(BlockSensitiveKind::OpaqueScalar),
                None => Some(BlockSensitiveKind::ObjectOrNonScalar),
            },
            _ => Some(BlockSensitiveKind::ObjectOrNonScalar),
        }),
        _ => None,
    }
}
