use super::*;

pub(crate) fn stmt_references_var(stmt: &Stmt<'_>, target: &str) -> bool {
    fn in_call_arg(arg: &minijinja::machinery::ast::CallArg<'_>, target: &str) -> bool {
        match arg {
            minijinja::machinery::ast::CallArg::Pos(e)
            | minijinja::machinery::ast::CallArg::Kwarg(_, e)
            | minijinja::machinery::ast::CallArg::PosSplat(e)
            | minijinja::machinery::ast::CallArg::KwargSplat(e) => in_expr(e, target),
        }
    }
    fn in_expr(expr: &Expr<'_>, target: &str) -> bool {
        match expr {
            Expr::Var(v) => v.id == target,
            Expr::Const(_) => false,
            Expr::GetAttr(g) => in_expr(&g.expr, target),
            Expr::GetItem(g) => in_expr(&g.expr, target) || in_expr(&g.subscript_expr, target),
            Expr::Slice(s) => {
                in_expr(&s.expr, target)
                    || s.start.as_ref().is_some_and(|e| in_expr(e, target))
                    || s.stop.as_ref().is_some_and(|e| in_expr(e, target))
                    || s.step.as_ref().is_some_and(|e| in_expr(e, target))
            }
            Expr::UnaryOp(u) => in_expr(&u.expr, target),
            Expr::BinOp(b) => in_expr(&b.left, target) || in_expr(&b.right, target),
            Expr::Compare(c) => {
                in_expr(&c.expr, target) || c.ops.iter().any(|o| in_expr(&o.expr, target))
            }
            Expr::IfExpr(i) => {
                in_expr(&i.test_expr, target)
                    || in_expr(&i.true_expr, target)
                    || i.false_expr.as_ref().is_some_and(|e| in_expr(e, target))
            }
            Expr::List(l) => l.items.iter().any(|e| in_expr(e, target)),
            Expr::Tuple(t) => t.items.iter().any(|e| in_expr(e, target)),
            Expr::Map(m) => m.keys.iter().chain(&m.values).any(|e| in_expr(e, target)),
            Expr::Filter(f) => {
                f.expr.as_ref().is_some_and(|e| in_expr(e, target))
                    || f.args.iter().any(|a| in_call_arg(a, target))
            }
            Expr::Test(t) => {
                in_expr(&t.expr, target) || t.args.iter().any(|a| in_call_arg(a, target))
            }
            Expr::Call(c) => {
                in_expr(&c.expr, target) || c.args.iter().any(|a| in_call_arg(a, target))
            }
        }
    }
    match stmt {
        Stmt::Template(t) => t.children.iter().any(|c| stmt_references_var(c, target)),
        Stmt::EmitExpr(e) => in_expr(&e.expr, target),
        Stmt::ForLoop(f) => {
            in_expr(&f.iter, target)
                || f.filter_expr.as_ref().is_some_and(|e| in_expr(e, target))
                || f.body
                    .iter()
                    .chain(&f.else_body)
                    .any(|c| stmt_references_var(c, target))
        }
        Stmt::IfCond(i) => {
            in_expr(&i.expr, target)
                || i.true_body
                    .iter()
                    .chain(&i.false_body)
                    .any(|c| stmt_references_var(c, target))
        }
        Stmt::WithBlock(w) => {
            w.assignments.iter().any(|(_, v)| in_expr(v, target))
                || w.body.iter().any(|c| stmt_references_var(c, target))
        }
        Stmt::Set(s) => in_expr(&s.expr, target),
        Stmt::SetBlock(sb) => sb.body.iter().any(|c| stmt_references_var(c, target)),
        Stmt::Macro(m) => m.body.iter().any(|c| stmt_references_var(c, target)),
        Stmt::CallBlock(cb) => {
            cb.call.args.iter().any(|a| in_call_arg(a, target))
                || cb
                    .macro_decl
                    .body
                    .iter()
                    .any(|c| stmt_references_var(c, target))
        }
        Stmt::Block(b) => b.body.iter().any(|c| stmt_references_var(c, target)),
        Stmt::FilterBlock(fb) => fb.body.iter().any(|c| stmt_references_var(c, target)),
        Stmt::Do(d) => in_expr(&d.call.expr, target),
        _ => false,
    }
}
