use super::*;

pub(super) fn parse_od_icon_call_ext<'a>(
    expr: &'a Expr<'_>,
    allow_field_path: bool,
) -> Result<Option<(OdIconNameArg<'a>, Option<&'a str>)>, &'static str> {
    let Expr::Call(call) = expr else {
        return Ok(None);
    };
    let Expr::Var(var) = &call.expr else {
        return Ok(None);
    };
    if var.id != "od_icon" {
        return Ok(None);
    }
    let [
        minijinja::machinery::ast::CallArg::Pos(first_arg),
        rest @ ..,
    ] = call.args.as_slice()
    else {
        return Err("od_icon() requires a string literal name and an optional class.");
    };
    let arg = match first_arg {
        Expr::Const(name) => {
            let name = name
                .value
                .as_str()
                .ok_or("od_icon() name must be a string literal.")?;
            if opendash_core::icons::lookup_core_icon_paths(name).is_none() {
                return Err("od_icon() icon name does not exist in the core registry.");
            }
            OdIconNameArg::Literal(name)
        }
        other if allow_field_path => {
            let Some((root, attrs)) = extract_attr_chain(other) else {
                return Err("od_icon() requires a string literal name and an optional class.");
            };
            if attrs.last().copied() != Some("name") || attrs.is_empty() {
                return Err("Dynamic od_icon() must pass a field path ending in `.name`.");
            }
            OdIconNameArg::FieldNamePath(root, attrs)
        }
        _ => return Err("od_icon() requires a string literal name and an optional class."),
    };
    let class = match rest {
        [] => None,
        [minijinja::machinery::ast::CallArg::Pos(Expr::Const(class))]
        | [minijinja::machinery::ast::CallArg::Kwarg("class", Expr::Const(class))] => {
            let class = class
                .value
                .as_str()
                .ok_or("od_icon() class must be a string literal.")?;
            if !opendash_core::icons::valid_icon_class_attr(class) {
                return Err("od_icon() has an invalid class.");
            }
            Some(class)
        }
        _ => return Err("od_icon() only accepts name and an optional string literal class."),
    };
    Ok(Some((arg, class)))
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct HtmlDepths {
    pub(super) svg: usize,
    pub(super) math: usize,
    pub(super) form: usize,
}

pub(super) fn extract_attr_chain<'a>(expr: &'a Expr<'a>) -> Option<(&'a str, Vec<&'a str>)> {
    let mut attrs = Vec::new();
    let mut cur = expr;
    while let Expr::GetAttr(g) = cur {
        attrs.push(g.name);
        cur = &g.expr;
    }
    let Expr::Var(v) = cur else {
        return None;
    };
    attrs.reverse();
    Some((v.id, attrs))
}

/// Full-document themes can use a theme-specific name or a dynamic field.
/// Validate class arguments without restricting names to the Core registry.
pub(super) fn validate_trusted_icon_args(expr: &Expr<'_>) -> Result<(), &'static str> {
    use minijinja::machinery::ast::CallArg;
    if let Expr::Call(call) = expr
        && matches!(&call.expr,Expr::Var(v) if v.id=="od_icon")
    {
        match call.args.as_slice() {
            [CallArg::Pos(_)] => {}
            [
                CallArg::Pos(_),
                CallArg::Pos(value) | CallArg::Kwarg("class", value),
            ] => {
                if let Expr::Const(literal) = value
                    && !literal
                        .value
                        .as_str()
                        .is_some_and(opendash_core::icons::valid_icon_class_attr)
                {
                    return Err("od_icon() has an invalid class.");
                }
            }
            _ => return Err("od_icon() only accepts name and an optional class."),
        }
    }
    Ok(())
}
