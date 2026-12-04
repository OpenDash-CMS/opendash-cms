use super::*;

pub(crate) fn collect_composition_sites(
    stmt: &Stmt<'_>,
    source: &str,
    in_for_or_set_block: bool,
    sites: &mut Vec<CompositionSite>,
) -> Result<(), &'static str> {
    match stmt {
        Stmt::Template(t) => {
            for child in &t.children {
                collect_composition_sites(child, source, in_for_or_set_block, sites)?;
            }
        }
        Stmt::EmitExpr(e) => {
            if parse_od_icon_call_ext(&e.expr, true)?.is_some()
                || parse_od_image_call(&e.expr)?.is_some()
                || parse_od_hook_call(&e.expr)?.is_some()
            {
                return Ok(());
            }
            let Some(call) = parse_composition_call(&e.expr)? else {
                return Ok(());
            };
            if in_for_or_set_block {
                return Err("od_part/od_content không được nằm trong for hoặc set block.");
            }
            let start = e.span().start_offset as usize;
            let expr_end = e.span().end_offset as usize;
            if start >= source.len()
                || expr_end > source.len()
                || !source[start..].starts_with("{{")
            {
                return Err("od_part/od_content chỉ được xuất hiện ở phần thân HTML.");
            }
            // The AST span covers '{{' through the final expression token,
            // but not the closing '}}'. Search only after that token so a
            // quoted string containing '}}' cannot truncate the replacement.
            let suffix = source
                .get(expr_end..)
                .ok_or("Vị trí biểu thức composition không hợp lệ.")?;
            let close = suffix
                .find("}}")
                .ok_or("od_part/od_content thiếu dấu đóng.")?;
            if !suffix[..close]
                .chars()
                .all(|ch| ch.is_whitespace() || ch == '-')
            {
                return Err("Biểu thức composition chứa token ngoài allowlist.");
            }
            sites.push(CompositionSite {
                start,
                end: expr_end + close + 2,
                call,
            });
        }
        Stmt::ForLoop(f) => {
            validate_expr(&f.target)?;
            validate_expr(&f.iter)?;
            if let Some(expr) = &f.filter_expr {
                validate_expr(expr)?;
            }
            for child in f.body.iter().chain(&f.else_body) {
                collect_composition_sites(child, source, true, sites)?;
            }
        }
        Stmt::IfCond(i) => {
            validate_expr(&i.expr)?;
            for child in i.true_body.iter().chain(&i.false_body) {
                collect_composition_sites(child, source, in_for_or_set_block, sites)?;
            }
        }
        Stmt::WithBlock(w) => {
            for (key, val) in &w.assignments {
                validate_expr(key)?;
                validate_expr(val)?;
            }
            for child in &w.body {
                collect_composition_sites(child, source, in_for_or_set_block, sites)?;
            }
        }
        Stmt::SetBlock(sb) => {
            if sb.filter.is_some() {
                return Err("C-SEC cấm modifier filter trong khối set.");
            }
            validate_expr(&sb.target)?;
            for child in &sb.body {
                collect_composition_sites(child, source, true, sites)?;
            }
        }
        _ => validate_stmt(stmt)?,
    }
    Ok(())
}

pub(crate) fn validate_stmt_with_icons_ext(
    stmt: &Stmt<'_>,
    allow_od_icon: bool,
    allow_dynamic_icon: bool,
    in_set_block: bool,
) -> Result<(), &'static str> {
    match stmt {
        Stmt::Template(t) => {
            for child in &t.children {
                validate_stmt_with_icons_ext(
                    child,
                    allow_od_icon,
                    allow_dynamic_icon,
                    in_set_block,
                )?;
            }
            Ok(())
        }
        Stmt::EmitRaw(_) => Ok(()),
        Stmt::EmitExpr(e) => {
            if allow_od_icon
                && !in_set_block
                && (parse_od_icon_call_ext(&e.expr, allow_dynamic_icon)?.is_some()
                    || parse_od_image_call(&e.expr)?.is_some()
                    || parse_od_hook_call(&e.expr)?.is_some())
            {
                Ok(())
            } else {
                validate_expr(&e.expr)
            }
        }
        Stmt::ForLoop(f) => {
            validate_expr(&f.target)?;
            validate_expr(&f.iter)?;
            if let Some(cond) = &f.filter_expr {
                validate_expr(cond)?;
            }
            for child in &f.body {
                validate_stmt_with_icons_ext(
                    child,
                    allow_od_icon,
                    allow_dynamic_icon,
                    in_set_block,
                )?;
            }
            for child in &f.else_body {
                validate_stmt_with_icons_ext(
                    child,
                    allow_od_icon,
                    allow_dynamic_icon,
                    in_set_block,
                )?;
            }
            Ok(())
        }
        Stmt::IfCond(i) => {
            validate_expr(&i.expr)?;
            for child in &i.true_body {
                validate_stmt_with_icons_ext(
                    child,
                    allow_od_icon,
                    allow_dynamic_icon,
                    in_set_block,
                )?;
            }
            for child in &i.false_body {
                validate_stmt_with_icons_ext(
                    child,
                    allow_od_icon,
                    allow_dynamic_icon,
                    in_set_block,
                )?;
            }
            Ok(())
        }
        Stmt::WithBlock(w) => {
            for (k, v) in &w.assignments {
                validate_expr(k)?;
                validate_expr(v)?;
            }
            for child in &w.body {
                validate_stmt_with_icons_ext(
                    child,
                    allow_od_icon,
                    allow_dynamic_icon,
                    in_set_block,
                )?;
            }
            Ok(())
        }
        Stmt::Set(s) => {
            validate_expr(&s.target)?;
            validate_expr(&s.expr)
        }
        Stmt::SetBlock(sb) => {
            if sb.filter.is_some() {
                return Err("C-SEC cấm modifier filter trong khối set.");
            }
            validate_expr(&sb.target)?;
            for child in &sb.body {
                validate_stmt_with_icons_ext(child, allow_od_icon, allow_dynamic_icon, true)?;
            }
            Ok(())
        }
        Stmt::Macro(m) => {
            for child in &m.body {
                validate_stmt_with_icons_ext(
                    child,
                    allow_od_icon,
                    allow_dynamic_icon,
                    in_set_block,
                )?;
            }
            Ok(())
        }
        Stmt::CallBlock(cb) => {
            validate_expr(&cb.call.expr)?;
            for arg in &cb.call.args {
                validate_call_arg(arg)?;
            }
            for child in &cb.macro_decl.body {
                validate_stmt_with_icons_ext(
                    child,
                    allow_od_icon,
                    allow_dynamic_icon,
                    in_set_block,
                )?;
            }
            Ok(())
        }
        Stmt::Block(b) => {
            for child in &b.body {
                validate_stmt_with_icons_ext(
                    child,
                    allow_od_icon,
                    allow_dynamic_icon,
                    in_set_block,
                )?;
            }
            Ok(())
        }
        Stmt::Extends(e) => validate_expr(&e.name),
        Stmt::Include(inc) => validate_expr(&inc.name),
        Stmt::Import(imp) => validate_expr(&imp.expr),
        Stmt::FromImport(fi) => validate_expr(&fi.expr),
        Stmt::AutoEscape(_) | Stmt::FilterBlock(_) | Stmt::Do(_) => {
            Err("Template sử dụng câu lệnh MiniJinja bị C-SEC cấm.")
        }
    }
}

pub(crate) fn collect_t_keys_stmt(stmt: &Stmt<'_>, out: &mut BTreeSet<String>) {
    match stmt {
        Stmt::Template(t) => {
            for child in &t.children {
                collect_t_keys_stmt(child, out);
            }
        }
        Stmt::EmitExpr(e) => collect_t_keys_expr(&e.expr, out),
        Stmt::ForLoop(f) => {
            collect_t_keys_expr(&f.iter, out);
            if let Some(cond) = &f.filter_expr {
                collect_t_keys_expr(cond, out);
            }
            for child in f.body.iter().chain(&f.else_body) {
                collect_t_keys_stmt(child, out);
            }
        }
        Stmt::IfCond(i) => {
            collect_t_keys_expr(&i.expr, out);
            for child in i.true_body.iter().chain(&i.false_body) {
                collect_t_keys_stmt(child, out);
            }
        }
        Stmt::WithBlock(w) => {
            for (_, val) in &w.assignments {
                collect_t_keys_expr(val, out);
            }
            for child in &w.body {
                collect_t_keys_stmt(child, out);
            }
        }
        Stmt::Set(s) => collect_t_keys_expr(&s.expr, out),
        Stmt::SetBlock(sb) => {
            if let Some(filter) = &sb.filter {
                collect_t_keys_expr(filter, out);
            }
            for child in &sb.body {
                collect_t_keys_stmt(child, out);
            }
        }
            _ => {}
    }
}

pub(crate) fn collect_trusted_composition_sites(
    stmt: &Stmt<'_>,
    source: &str,
    in_for_or_set_block: bool,
    sites: &mut Vec<CompositionSite>,
) -> Result<(), &'static str> {
    fn reject_nested_composition_in_expr(expr: &Expr<'_>) -> Result<(), &'static str> {
        use minijinja::machinery::ast::CallArg;
        let check_arg = |a: &CallArg<'_>| match a {
            CallArg::Pos(e) | CallArg::Kwarg(_, e) | CallArg::PosSplat(e) | CallArg::KwargSplat(e) => {
                reject_nested_composition_in_expr(e)
            }
        };
        match expr {
            Expr::Call(c) => {
                if let Expr::Var(v) = &c.expr && matches!(v.id, "od_part" | "od_content") {
                    return Err("od_part/od_content không được lồng hoặc gọi trong biểu thức.");
                }
                reject_nested_composition_in_expr(&c.expr)?;
                c.args.iter().try_for_each(check_arg)
            }
            Expr::GetAttr(g) => reject_nested_composition_in_expr(&g.expr),
            Expr::GetItem(g) => reject_nested_composition_in_expr(&g.expr).and(reject_nested_composition_in_expr(&g.subscript_expr)),
            Expr::Slice(s) => reject_nested_composition_in_expr(&s.expr)
                .and(s.start.as_ref().map_or(Ok(()), reject_nested_composition_in_expr))
                .and(s.stop.as_ref().map_or(Ok(()), reject_nested_composition_in_expr))
                .and(s.step.as_ref().map_or(Ok(()), reject_nested_composition_in_expr)),
            Expr::UnaryOp(u) => reject_nested_composition_in_expr(&u.expr),
            Expr::BinOp(b) => reject_nested_composition_in_expr(&b.left).and(reject_nested_composition_in_expr(&b.right)),
            Expr::Compare(c) => reject_nested_composition_in_expr(&c.expr).and(c.ops.iter().try_for_each(|o| reject_nested_composition_in_expr(&o.expr))),
            Expr::IfExpr(i) => reject_nested_composition_in_expr(&i.test_expr).and(reject_nested_composition_in_expr(&i.true_expr)).and(i.false_expr.as_ref().map_or(Ok(()), reject_nested_composition_in_expr)),
            Expr::List(l) => l.items.iter().try_for_each(reject_nested_composition_in_expr),
            Expr::Tuple(t) => t.items.iter().try_for_each(reject_nested_composition_in_expr),
            Expr::Map(m) => m.keys.iter().chain(&m.values).try_for_each(reject_nested_composition_in_expr),
            Expr::Filter(f) => f.expr.as_ref().map_or(Ok(()), reject_nested_composition_in_expr).and(f.args.iter().try_for_each(check_arg)),
            Expr::Test(t) => reject_nested_composition_in_expr(&t.expr).and(t.args.iter().try_for_each(check_arg)),
            Expr::Var(_) | Expr::Const(_) => Ok(()),
        }
    }

    match stmt {
        Stmt::Template(t) => {
            for child in &t.children {
                collect_trusted_composition_sites(child, source, in_for_or_set_block, sites)?;
            }
        }
        Stmt::EmitExpr(e) => {
            let Expr::Call(call) = &e.expr else {
                return reject_nested_composition_in_expr(&e.expr);
            };
            let Expr::Var(var) = &call.expr else {
                return reject_nested_composition_in_expr(&e.expr);
            };
            let call_kind = match var.id {
                "od_content" => {
                    if !call.args.is_empty() {
                        return Err("od_content() không nhận tham số.");
                    }
                    CompositionCall::Content
                }
                "od_part" => {
                    let [minijinja::machinery::ast::CallArg::Pos(Expr::Const(value))] =
                        call.args.as_slice()
                    else {
                        return Err("od_part chỉ chấp nhận khóa part dạng chuỗi hằng số.");
                    };
                    let key = value
                        .value
                        .as_str()
                        .ok_or("od_part() phải dùng string literal.")?;
                    if !valid_part_key(key) {
                        return Err("od_part key không hợp lệ.");
                    }
                    CompositionCall::Part(key.to_owned())
                }
                _ => return reject_nested_composition_in_expr(&e.expr),
            };
            if in_for_or_set_block {
                return Err("od_part/od_content không được nằm trong for hoặc set block.");
            }
            let start = e.span().start_offset as usize;
            let expr_end = e.span().end_offset as usize;
            if start >= source.len()
                || expr_end > source.len()
                || !source[start..].starts_with("{{")
            {
                return Err("od_part/od_content chỉ được xuất hiện ở phần thân HTML.");
            }
            let suffix = source
                .get(expr_end..)
                .ok_or("Vị trí biểu thức composition không hợp lệ.")?;
            let close = suffix
                .find("}}")
                .ok_or("od_part/od_content thiếu dấu đóng.")?;
            if !suffix[..close]
                .chars()
                .all(|ch| ch.is_whitespace() || ch == '-')
            {
                return Err("Biểu thức composition chứa token ngoài allowlist.");
            }
            sites.push(CompositionSite {
                start,
                end: expr_end + close + 2,
                call: call_kind,
            });
        }
        Stmt::Set(s) => {
            reject_nested_composition_in_expr(&s.expr)?;
        }
        Stmt::Do(d) => {
            reject_nested_composition_in_expr(&d.call.expr)?;
        }
        Stmt::ForLoop(f) => {
            reject_nested_composition_in_expr(&f.iter)?;
            if let Some(cond) = &f.filter_expr {
                reject_nested_composition_in_expr(cond)?;
            }
            for child in f.body.iter().chain(&f.else_body) {
                collect_trusted_composition_sites(child, source, true, sites)?;
            }
        }
        Stmt::IfCond(i) => {
            reject_nested_composition_in_expr(&i.expr)?;
            for child in i.true_body.iter().chain(&i.false_body) {
                collect_trusted_composition_sites(child, source, in_for_or_set_block, sites)?;
            }
        }
        Stmt::WithBlock(w) => {
            for (_, val) in &w.assignments {
                reject_nested_composition_in_expr(val)?;
            }
            for child in &w.body {
                collect_trusted_composition_sites(child, source, in_for_or_set_block, sites)?;
            }
        }
        Stmt::SetBlock(sb) => {
            for child in &sb.body {
                collect_trusted_composition_sites(child, source, true, sites)?;
            }
        }
        Stmt::Macro(m) => {
            for child in &m.body {
                collect_trusted_composition_sites(child, source, in_for_or_set_block, sites)?;
            }
        }
        Stmt::CallBlock(cb) => {
            for child in &cb.macro_decl.body {
                collect_trusted_composition_sites(child, source, in_for_or_set_block, sites)?;
            }
        }
        Stmt::Block(b) => {
            for child in &b.body {
                collect_trusted_composition_sites(child, source, in_for_or_set_block, sites)?;
            }
        }
        Stmt::FilterBlock(fb) => {
            for child in &fb.body {
                collect_trusted_composition_sites(child, source, in_for_or_set_block, sites)?;
            }
        }
        _ => {}
    }
    Ok(())
}

pub(crate) fn detect_theme_template_usage_flags(stmt: &Stmt<'_>) -> ThemeTemplateUsageFlags {
    fn walk_stmt(stmt: &Stmt<'_>, usage: &mut ThemeTemplateUsageFlags) {
        match stmt {
            Stmt::Template(t) => t.children.iter().for_each(|c| walk_stmt(c, usage)),
            Stmt::EmitExpr(e) => record_usage_flags_in_expr(&e.expr, usage),
            Stmt::ForLoop(f) => {
                record_usage_flags_in_expr(&f.iter, usage);
                if let Some(cond) = &f.filter_expr {
                    record_usage_flags_in_expr(cond, usage);
                }
                f.body.iter().chain(&f.else_body).for_each(|c| walk_stmt(c, usage));
            }
            Stmt::IfCond(i) => {
                record_usage_flags_in_expr(&i.expr, usage);
                i.true_body.iter().chain(&i.false_body).for_each(|c| walk_stmt(c, usage));
            }
            Stmt::WithBlock(w) => {
                w.assignments.iter().for_each(|(_, v)| record_usage_flags_in_expr(v, usage));
                w.body.iter().for_each(|c| walk_stmt(c, usage));
            }
            Stmt::Set(s) => record_usage_flags_in_expr(&s.expr, usage),
            Stmt::SetBlock(sb) => sb.body.iter().for_each(|c| walk_stmt(c, usage)),
            Stmt::Macro(m) => m.body.iter().for_each(|c| walk_stmt(c, usage)),
            Stmt::CallBlock(cb) => cb.macro_decl.body.iter().for_each(|c| walk_stmt(c, usage)),
            Stmt::Block(b) => b.body.iter().for_each(|c| walk_stmt(c, usage)),
            Stmt::FilterBlock(fb) => fb.body.iter().for_each(|c| walk_stmt(c, usage)),
            Stmt::Do(d) => record_usage_flags_in_expr(&d.call.expr, usage),
            _ => {}
        }
    }
    let mut usage = ThemeTemplateUsageFlags::default();
    walk_stmt(stmt, &mut usage);
    usage
}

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
            Expr::Map(m) => m
                .keys
                .iter()
                .chain(&m.values)
                .any(|e| in_expr(e, target)),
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
                || f.body.iter().chain(&f.else_body).any(|c| stmt_references_var(c, target))
        }
        Stmt::IfCond(i) => {
            in_expr(&i.expr, target)
                || i.true_body.iter().chain(&i.false_body).any(|c| stmt_references_var(c, target))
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
                || cb.macro_decl.body.iter().any(|c| stmt_references_var(c, target))
        }
        Stmt::Block(b) => b.body.iter().any(|c| stmt_references_var(c, target)),
        Stmt::FilterBlock(fb) => fb.body.iter().any(|c| stmt_references_var(c, target)),
        Stmt::Do(d) => in_expr(&d.call.expr, target),
        _ => false,
    }
}
