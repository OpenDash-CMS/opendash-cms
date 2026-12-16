use super::*;

/// Collects every `t.<key>` translation key referenced by a theme template AST.
pub fn collect_theme_translation_keys(source: &str) -> Result<BTreeSet<String>, &'static str> {
    let ast = parse(source, "theme-l10n", SyntaxConfig::default())
        .map_err(|_| "Cú pháp theme MiniJinja không hợp lệ.")?;
    let mut keys = BTreeSet::new();
    collect_t_keys_stmt(&ast, &mut keys);
    Ok(keys)
}

pub(crate) fn collect_t_keys_expr(expr: &Expr<'_>, out: &mut BTreeSet<String>) {
    match expr {
        Expr::GetAttr(g) => {
            if matches!(&g.expr, Expr::Var(v) if v.id == "t") {
                out.insert(g.name.to_owned());
            } else {
                collect_t_keys_expr(&g.expr, out);
            }
        }
        Expr::GetItem(g) => {
            collect_t_keys_expr(&g.expr, out);
            collect_t_keys_expr(&g.subscript_expr, out);
        }
        Expr::Slice(s) => {
            collect_t_keys_expr(&s.expr, out);
            if let Some(start) = &s.start {
                collect_t_keys_expr(start, out);
            }
            if let Some(stop) = &s.stop {
                collect_t_keys_expr(stop, out);
            }
            if let Some(step) = &s.step {
                collect_t_keys_expr(step, out);
            }
        }
        Expr::UnaryOp(u) => collect_t_keys_expr(&u.expr, out),
        Expr::BinOp(b) => {
            collect_t_keys_expr(&b.left, out);
            collect_t_keys_expr(&b.right, out);
        }
        Expr::Compare(c) => {
            collect_t_keys_expr(&c.expr, out);
            for op in &c.ops {
                collect_t_keys_expr(&op.expr, out);
            }
        }
        Expr::IfExpr(i) => {
            collect_t_keys_expr(&i.test_expr, out);
            collect_t_keys_expr(&i.true_expr, out);
            if let Some(f) = &i.false_expr {
                collect_t_keys_expr(f, out);
            }
        }
        Expr::List(l) => {
            for item in &l.items {
                collect_t_keys_expr(item, out);
            }
        }
        Expr::Tuple(t) => {
            for item in &t.items {
                collect_t_keys_expr(item, out);
            }
        }
        Expr::Map(m) => {
            for (k, v) in m.keys.iter().zip(m.values.iter()) {
                collect_t_keys_expr(k, out);
                collect_t_keys_expr(v, out);
            }
        }
        Expr::Filter(f) => {
            if let Some(e) = &f.expr {
                collect_t_keys_expr(e, out);
            }
            for arg in &f.args {
                collect_t_keys_call_arg(arg, out);
            }
        }
        Expr::Test(t) => {
            collect_t_keys_expr(&t.expr, out);
            for arg in &t.args {
                collect_t_keys_call_arg(arg, out);
            }
        }
        Expr::Call(call) => {
            for arg in &call.args {
                collect_t_keys_call_arg(arg, out);
            }
        }
        Expr::Var(_) | Expr::Const(_) => {}
    }
}

pub(crate) fn collect_t_keys_call_arg(
    arg: &minijinja::machinery::ast::CallArg<'_>,
    out: &mut BTreeSet<String>,
) {
    match arg {
        minijinja::machinery::ast::CallArg::Pos(e)
        | minijinja::machinery::ast::CallArg::Kwarg(_, e)
        | minijinja::machinery::ast::CallArg::PosSplat(e)
        | minijinja::machinery::ast::CallArg::KwargSplat(e) => collect_t_keys_expr(e, out),
    }
}
