use super::*;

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
