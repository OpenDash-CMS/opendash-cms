use super::*;

/// Validates an admin-authored trusted declarative `block.json` v1 `render.html`
/// template: checks empty/size limits, internal nonce/marker spoofing, MiniJinja syntax,
/// `children_html` usage vs `supports_children`, and `</style` breakout.
pub fn validate_block_template_trusted(
    block_id: &str,
    source: &str,
    schema: &opendash_core::block_schema::BlockSchema,
) -> Result<(), &'static str> {
    validate_block_template_trusted_with_children(
        block_id,
        source,
        schema,
        schema.supports_children,
    )
}

pub fn validate_block_template_trusted_with_children(
    block_id: &str,
    source: &str,
    schema: &opendash_core::block_schema::BlockSchema,
    supports_children: bool,
) -> Result<(), &'static str> {
    validate_block_template_trusted_with_policy(block_id, source, schema, supports_children, None)
}

pub fn trusted_block_environment_with_loader(
    loader_templates: &BTreeMap<String, String>,
) -> minijinja::Environment<'static> {
    let mut env = trusted_block_environment_core();
    if !loader_templates.is_empty() {
        let map = loader_templates.clone();
        env.set_loader(move |name| Ok(map.get(name).cloned()));
    }
    env
}

pub fn validate_block_template_trusted_with_policy(
    block_id: &str,
    source: &str,
    _schema: &opendash_core::block_schema::BlockSchema,
    supports_children: bool,
    theme_policy: Option<&ThemeUrlPolicy>,
) -> Result<(), &'static str> {
    use minijinja::{machinery::parse, syntax::SyntaxConfig};
    use std::collections::BTreeSet;

    if source.trim().is_empty() {
        return Err("Template block không được để trống.");
    }
    if source.len() > MAX_RENDERED_HTML_BYTES {
        return Err("Template block vượt giới hạn 8 MiB.");
    }
    if super::css_trust::contains_forbidden_block_marker(source) {
        return Err("Template block chứa chuỗi nonce nội bộ bị cấm.");
    }
    let ast = parse(source, block_id, SyntaxConfig::default())
        .map_err(|_| "Cú pháp MiniJinja của template block không hợp lệ.")?;
    if !supports_children && stmt_references_var(&ast, "children_html") {
        return Err("Block có supports_children = false không được sử dụng biến children_html.");
    }
    super::css_trust::validate_trusted_rendered_style_tags(source)?;

    let empty_loader = BTreeMap::new();
    let loader_map = theme_policy.map_or(&empty_loader, |p| p.block_loader_templates.as_ref());
    let mut root_refs = Vec::new();
    super::policy::collect_refs_in_stmts(std::slice::from_ref(&ast), &mut root_refs)?;
    if !root_refs.is_empty() || !loader_map.is_empty() {
        let mut queue: Vec<(String, usize)> = root_refs.into_iter().map(|r| (r, 1)).collect();
        let mut visited = BTreeSet::new();
        while let Some((target, depth)) = queue.pop() {
            if depth > 16 {
                return Err("Template block include depth exceeds 16 levels.");
            }
            if target == block_id {
                return Err("Template block cannot recursively include itself.");
            }
            if !visited.insert(target.clone()) {
                continue;
            }
            let Some(helper_src) = loader_map.get(&target) else {
                return Err(
                    "Theme block references an included/imported partial that does not exist in theme loader templates.",
                );
            };
            if helper_src.len() > MAX_RENDERED_HTML_BYTES {
                return Err("Template block partial vượt giới hạn 8 MiB.");
            }
            if super::css_trust::contains_forbidden_block_marker(helper_src) {
                return Err("Template block partial chứa chuỗi nonce nội bộ bị cấm.");
            }
            let helper_ast = parse(helper_src, &target, SyntaxConfig::default())
                .map_err(|_| "Cú pháp MiniJinja của template block partial không hợp lệ.")?;
            if !supports_children && stmt_references_var(&helper_ast, "children_html") {
                return Err(
                    "Block có supports_children = false không được sử dụng biến children_html trong partial.",
                );
            }
            super::css_trust::validate_trusted_rendered_style_tags(helper_src)?;
            let mut next_refs = Vec::new();
            super::policy::collect_refs_in_stmts(
                std::slice::from_ref(&helper_ast),
                &mut next_refs,
            )?;
            for next in next_refs {
                queue.push((next, depth + 1));
            }
        }
    }

    let mut env = trusted_block_environment_with_loader(loader_map);
    env.add_template(block_id, source)
        .map_err(|_| "Không thể biên dịch template block trong môi trường tin cậy.")?;
    Ok(())
}
