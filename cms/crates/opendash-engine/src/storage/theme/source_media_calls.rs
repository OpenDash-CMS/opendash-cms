//! Static composition calls shared by media capture and source audit.
use super::ActiveTheme;
use minijinja::machinery::{
    Token,
    ast::{BinOpKind, CallArg, Expr, Stmt},
    parse, tokenize,
};
use std::collections::BTreeSet;

#[derive(Default)]
pub(super) struct Calls {
    pub direct: BTreeSet<String>,
    pub shop: BTreeSet<String>,
    pub diagnostic_literals: BTreeSet<String>,
    pub content: bool,
    pub opaque: bool,
}

fn overrides_shop(path: &str) -> bool {
    matches!(
        path,
        "commerce/shop.html" | "templates/commerce/shop.html" | "templates/commerce/shop.json"
    ) || path
        .strip_prefix("templates/commerce/")
        .and_then(|s| s.strip_suffix("/shop.json"))
        .is_some_and(|locale| !locale.is_empty() && !locale.contains('/'))
}

pub(super) fn classify(shell: &str, key: &str, theme: &ActiveTheme) -> Calls {
    let builtin = key == "page" && !theme.loader_templates.keys().any(|k| overrides_shop(k));
    classify_shell(shell, key, builtin, |part| {
        theme.parts.contains_key(part) && crate::theme::is_builder_part(theme, part)
    })
}

fn safe_statements(stmts: &[Stmt<'_>]) -> bool {
    stmts.iter().all(|stmt| match stmt {
        Stmt::EmitRaw(_) | Stmt::EmitExpr(_) => true,
        Stmt::IfCond(c) => safe_statements(&c.true_body) && safe_statements(&c.false_body),
        _ => false,
    })
}

fn shop_guard(expr: &Expr<'_>) -> bool {
    matches!(expr, Expr::BinOp(op)
        if matches!(op.op, BinOpKind::ScAnd)
        && matches!(&op.left, Expr::Test(t) if t.name == "defined" && t.args.is_empty()
            && matches!(&t.expr, Expr::Var(v) if v.id == "commerce"))
        && matches!(&op.right, Expr::Test(t) if t.name == "defined" && t.args.is_empty()
            && matches!(&t.expr, Expr::GetAttr(a) if a.name == "total_pages"
                && matches!(&a.expr, Expr::Var(v) if v.id == "commerce"))))
}

// MiniJinja represents both absent and empty else arms by an empty vector.
// Tokens disambiguate the two and account for opaque calls before deduplication.
// Only the AST below can grant access.
#[derive(Default)]
struct Syntax {
    calls: usize,
    outer_else: BTreeSet<u32>,
}
fn syntax(shell: &str) -> Option<Syntax> {
    let mut syntax = Syntax::default();
    let (mut statement, mut part, mut depth) = (false, false, 0usize);
    for item in tokenize(shell, false, Default::default()) {
        let (token, span) = item.ok()?;
        if statement {
            match token {
                Token::Ident("if") => depth += 1,
                Token::Ident("endif") => depth = depth.saturating_sub(1),
                Token::Ident("else" | "elif") if depth == 1 => {
                    syntax.outer_else.insert(span.start_offset);
                }
                _ => {}
            }
        }
        if part && matches!(token, Token::ParenOpen) {
            syntax.calls += 1;
        }
        part = matches!(token, Token::Ident("od_part"));
        statement = matches!(token, Token::BlockStart);
    }
    Some(syntax)
}

fn classify_shell(shell: &str, key: &str, builtin: bool, builder: impl Fn(&str) -> bool) -> Calls {
    let invalid = || Calls {
        opaque: true,
        ..Default::default()
    };
    let Ok(Stmt::Template(tree)) = parse(shell, key, Default::default()) else {
        return invalid();
    };
    let Some(tokens) = syntax(shell) else {
        return invalid();
    };
    let mut result = Calls::default();
    let mut recognized = 0;
    let safe = key == "page" && builtin && safe_statements(&tree.children);
    for stmt in &tree.children {
        let (body, conditional) = match stmt {
            Stmt::IfCond(c)
                if key == "page"
                    && shop_guard(&c.expr)
                    && c.false_body.is_empty()
                    && tokens
                        .outer_else
                        .range(c.span().start_offset..c.span().end_offset)
                        .next()
                        .is_none() =>
            {
                (c.true_body.as_slice(), true)
            }
            Stmt::EmitExpr(_) => (std::slice::from_ref(stmt), false),
            _ => continue,
        };
        for child in body {
            let Stmt::EmitExpr(emit) = child else {
                continue;
            };
            let Expr::Call(call) = &emit.expr else {
                continue;
            };
            let Expr::Var(name) = &call.expr else {
                continue;
            };
            if !conditional && name.id == "od_content" && call.args.is_empty() {
                result.content = true;
            }
            if name.id != "od_part" {
                continue;
            }
            let [CallArg::Pos(Expr::Const(arg))] = call.args.as_slice() else {
                continue;
            };
            let Some(part) = arg.value.as_str() else {
                continue;
            };
            let target = format!("part:{part}");
            result.diagnostic_literals.insert(target.clone());
            if conditional {
                // Same literal grammar as template-sec's valid_part_key.
                if !safe
                    || part.is_empty()
                    || part.len() > 128
                    || !part
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'/'))
                    || !builder(part)
                {
                    continue;
                }
                result.shop.insert(target);
            } else {
                result.direct.insert(target);
            }
            recognized += 1;
        }
    }
    result.opaque = tokens.calls != recognized;
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    const GUARD: &str = "commerce is defined and commerce.total_pages is defined";
    fn page(body: &str) -> String {
        format!("{{% if {GUARD} %}}{body}{{% endif %}}")
    }
    fn inspect(src: &str) -> Calls {
        classify_shell(src, "page", true, |k| k == "cover")
    }
    #[test]
    fn literal_parts_only() {
        let c = inspect(
            r#"{{ od_part('header') }}{{ od_part(key) }}{% if draft %}{{ od_part("private") }}{% endif %}{# {{ od_part("hidden") }} #}"#,
        );
        assert_eq!(c.direct, BTreeSet::from(["part:header".into()]));
        assert!(c.opaque && c.shop.is_empty());
    }

    #[test]
    fn direct_and_shop_are_distinct() {
        let mut s = page(
            r#"{% if option %}X{% else %}Y{% endif %}{{od_part("cover")}}{{ od_part('cover') }}{{ od_content() }}"#,
        );
        s.push_str(r#"{{ od_part('header') }}{# od_part(key) #}{{ "od_part('fake')" }}"#);
        let c = inspect(&s);
        assert_eq!(c.shop, BTreeSet::from(["part:cover".into()]));
        assert_eq!(c.direct, BTreeSet::from(["part:header".into()]));
        assert!(!c.opaque && !c.content);
        let c = inspect(&(s + "{{ od_content() }}{% if user %}{{od_part('cover')}}{% endif %}"));
        assert!(c.opaque && c.content && c.shop.len() == 1);
    }

    #[test]
    fn no_grant_for_uncertain_branches() {
        let literal = "{{ od_part('cover') }}";
        let good = page(literal);
        for src in [
            good.replace(" and ", " or "),
            good.replace("total_pages", "page"),
            good.replace("is defined and", "is not defined and"),
            good.replace(GUARD, &format!("{GUARD} and user")),
            good.replace("commerce.total_pages", "commerce['total_pages']"),
            good.replace("commerce is defined", "commerce is defined(1)"),
            good.replace("'cover'", "key"),
            good.replace("'cover'", "'cover', 1"),
            good.replace("'cover'", "'../cover'"),
            good.replace(literal, "{{ wrap(od_part('cover')) }}"),
            page(&format!("{literal}{{% else %}}")),
            page(&format!("{literal}{{% elif logged_in %}}x")),
            page(&format!("{{% if user %}}{literal}{{% endif %}}")),
            format!("{{% set commerce = other %}}{good}"),
            format!("{{% if x %}}{{% set od_part = other %}}{{% endif %}}{good}"),
            format!("{{% extends 'base' %}}{good}"),
            format!("{{% macro foo() %}}{good}{{% endmacro %}}"),
            format!("{{% for i in xs %}}{good}{{% endfor %}}"),
            format!("{good}{{% if broken %}}"),
        ] {
            let c = inspect(&src);
            assert!(c.shop.is_empty() && c.opaque, "{src}");
        }
        assert!(
            classify_shell(&good, "index", true, |_| true)
                .shop
                .is_empty()
        );
    }

    #[test]
    fn excluded_calls_remain_auditable() {
        for path in [
            "commerce/shop.html",
            "templates/commerce/shop.html",
            "templates/commerce/shop.json",
            "templates/commerce/vi/shop.json",
        ] {
            assert!(overrides_shop(path));
        }
        assert!(!overrides_shop("templates/commerce/cart.html"));
        let s = page("{{ od_part('cover') }}{{ od_part('missing') }}");
        let c = classify_shell(&s, "page", false, |_| true);
        assert!(c.opaque && c.shop.is_empty() && c.diagnostic_literals.len() == 2);
        let c = inspect(&s);
        assert!(c.opaque && c.shop.len() == 1 && c.diagnostic_literals.len() == 2);
    }
}
