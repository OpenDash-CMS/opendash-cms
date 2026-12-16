use super::*;

#[derive(Debug, Default, Clone, Copy)]
pub(crate) struct ThemeTemplateUsageFlags {
    pub(crate) uses_related_entries: bool,
    pub(crate) uses_recent_posts: bool,
    pub(crate) uses_taxonomies: bool,
}

pub(crate) fn record_usage_flags_in_call_arg(
    arg: &minijinja::machinery::ast::CallArg<'_>,
    usage: &mut ThemeTemplateUsageFlags,
) {
    match arg {
        minijinja::machinery::ast::CallArg::Pos(e)
        | minijinja::machinery::ast::CallArg::Kwarg(_, e)
        | minijinja::machinery::ast::CallArg::PosSplat(e)
        | minijinja::machinery::ast::CallArg::KwargSplat(e) => record_usage_flags_in_expr(e, usage),
    }
}

pub(crate) fn record_usage_flags_in_expr(expr: &Expr<'_>, usage: &mut ThemeTemplateUsageFlags) {
    match expr {
        Expr::Var(v) => {
            if v.id == "related_entries" {
                usage.uses_related_entries = true;
            } else if v.id == "recent_posts" {
                usage.uses_recent_posts = true;
            } else if v.id == "taxonomies" {
                usage.uses_taxonomies = true;
            }
        }
        Expr::Const(_) => {}
        Expr::Slice(s) => {
            record_usage_flags_in_expr(&s.expr, usage);
            if let Some(start) = &s.start {
                record_usage_flags_in_expr(start, usage);
            }
            if let Some(stop) = &s.stop {
                record_usage_flags_in_expr(stop, usage);
            }
            if let Some(step) = &s.step {
                record_usage_flags_in_expr(step, usage);
            }
        }
        Expr::UnaryOp(u) => record_usage_flags_in_expr(&u.expr, usage),
        Expr::BinOp(b) => {
            record_usage_flags_in_expr(&b.left, usage);
            record_usage_flags_in_expr(&b.right, usage);
        }
        Expr::Compare(c) => {
            record_usage_flags_in_expr(&c.expr, usage);
            for op in &c.ops {
                record_usage_flags_in_expr(&op.expr, usage);
            }
        }
        Expr::IfExpr(i) => {
            record_usage_flags_in_expr(&i.test_expr, usage);
            record_usage_flags_in_expr(&i.true_expr, usage);
            if let Some(f) = &i.false_expr {
                record_usage_flags_in_expr(f, usage);
            }
        }
        Expr::GetAttr(g) => record_usage_flags_in_expr(&g.expr, usage),
        Expr::GetItem(g) => {
            record_usage_flags_in_expr(&g.expr, usage);
            record_usage_flags_in_expr(&g.subscript_expr, usage);
        }
        Expr::List(l) => {
            for item in &l.items {
                record_usage_flags_in_expr(item, usage);
            }
        }
        Expr::Tuple(t) => {
            for item in &t.items {
                record_usage_flags_in_expr(item, usage);
            }
        }
        Expr::Map(m) => {
            for (k, v) in m.keys.iter().zip(m.values.iter()) {
                record_usage_flags_in_expr(k, usage);
                record_usage_flags_in_expr(v, usage);
            }
        }
        Expr::Filter(f) => {
            if let Some(e) = &f.expr {
                record_usage_flags_in_expr(e, usage);
            }
            for arg in &f.args {
                record_usage_flags_in_call_arg(arg, usage);
            }
        }
        Expr::Test(t) => {
            record_usage_flags_in_expr(&t.expr, usage);
            for arg in &t.args {
                record_usage_flags_in_call_arg(arg, usage);
            }
        }
        Expr::Call(c) => {
            record_usage_flags_in_expr(&c.expr, usage);
            for arg in &c.args {
                record_usage_flags_in_call_arg(arg, usage);
            }
        }
    }
}
