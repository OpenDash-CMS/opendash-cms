//! MiniJinja loader validation, transitive `od_part` discovery, and preview composition
//! for theme `partials/**`, `layouts/**`, and `macros/**`.

use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use sha2::{Digest, Sha256};

use super::*;

const PART_INHERITED_KEYS: &[&str] = &[
    "site",
    "menus",
    "options",
    "site_options",
    "theme_options",
    "custom_options",
    "theme_assets",
    "route",
    "locale",
    "t",
    "entry",
    "entries",
    "pagination",
    "breadcrumbs",
    "taxonomy",
    "search",
    "related_entries",
    "recent_posts",
    "taxonomies",
    "previous_url",
    "next_url",
    "archive_url",
    "content_type",
];

pub(crate) fn source_uses_loader_syntax(src: &str) -> bool {
    src.contains("{% extends")
        || src.contains("{%- extends")
        || src.contains("{% include")
        || src.contains("{%- include")
        || src.contains("{% import")
        || src.contains("{%- import")
        || src.contains("{% from ")
        || src.contains("{%- from ")
        || src.contains("{% macro")
        || src.contains("{%- macro")
}

pub(crate) fn loader_fingerprint_suffix(loader_templates: &BTreeMap<String, String>) -> String {
    if loader_templates.is_empty() {
        return String::new();
    }
    let mut h = Sha256::new();
    for (k, v) in loader_templates {
        h.update(k.as_bytes());
        h.update([0u8]);
        h.update(v.as_bytes());
        h.update([0u8]);
    }
    let hex: String = h
        .finalize()
        .iter()
        .take(8)
        .map(|b| format!("{b:02x}"))
        .collect();
    format!(":ldr-{hex}")
}

pub(crate) fn collect_part_inherited_context(
    state: &minijinja::State,
    extra: BTreeMap<String, Value>,
) -> Value {
    let mut base: BTreeMap<String, Value> = PART_INHERITED_KEYS
        .iter()
        .filter_map(|k| state.lookup(k).map(|v| ((*k).to_owned(), v)))
        .collect();
    base.extend(extra);
    Value::from(base)
}

pub(crate) fn collect_refs_in_stmts<'a>(
    stmts: &[Stmt<'a>],
    out: &mut Vec<String>,
) -> Result<(), &'static str> {
    for stmt in stmts {
        match stmt {
            Stmt::EmitExpr(e) => {
                crate::template_sec::theme_validator::validate_trusted_icon_args(&e.expr)?
            }
            Stmt::Set(e) => {
                crate::template_sec::theme_validator::validate_trusted_icon_args(&e.expr)?
            }
            Stmt::Template(t) => collect_refs_in_stmts(&t.children, out)?,
            Stmt::IfCond(c) => {
                collect_refs_in_stmts(&c.true_body, out)?;
                collect_refs_in_stmts(&c.false_body, out)?;
            }
            Stmt::ForLoop(f) => {
                collect_refs_in_stmts(&f.body, out)?;
                collect_refs_in_stmts(&f.else_body, out)?;
            }
            Stmt::WithBlock(w) => collect_refs_in_stmts(&w.body, out)?,
            Stmt::SetBlock(s) => collect_refs_in_stmts(&s.body, out)?,
            Stmt::Macro(m) => collect_refs_in_stmts(&m.body, out)?,
            Stmt::CallBlock(cb) => collect_refs_in_stmts(&cb.macro_decl.body, out)?,
            Stmt::Block(b) => collect_refs_in_stmts(&b.body, out)?,
            Stmt::Extends(s) => {
                if let Expr::Const(c) = &s.name
                    && let Some(target) = c.value.as_str()
                {
                    out.push(target.to_owned());
                }
            }
            Stmt::Include(s) => {
                if let Expr::Const(c) = &s.name
                    && let Some(target) = c.value.as_str()
                {
                    out.push(target.to_owned());
                }
            }
            Stmt::Import(s) => {
                if let Expr::Const(c) = &s.expr
                    && let Some(target) = c.value.as_str()
                {
                    out.push(target.to_owned());
                }
            }
            Stmt::FromImport(s) => {
                if let Expr::Const(c) = &s.expr
                    && let Some(target) = c.value.as_str()
                {
                    out.push(target.to_owned());
                }
            }
            _ => {}
        }
    }
    Ok(())
}

fn collect_od_parts_in_expr<'a>(expr: &Expr<'a>, out: &mut Vec<String>) {
    match expr {
        Expr::Call(c) => {
            if let Expr::Var(v) = &c.expr
                && v.id == "od_part"
                && let Some(minijinja::machinery::ast::CallArg::Pos(Expr::Const(arg))) =
                    c.args.first()
                && let Some(key) = arg.value.as_str()
            {
                out.push(key.to_owned());
            }
            for arg in &c.args {
                match arg {
                    minijinja::machinery::ast::CallArg::Pos(e)
                    | minijinja::machinery::ast::CallArg::Kwarg(_, e)
                    | minijinja::machinery::ast::CallArg::PosSplat(e)
                    | minijinja::machinery::ast::CallArg::KwargSplat(e) => {
                        collect_od_parts_in_expr(e, out)
                    }
                }
            }
        }
        Expr::IfExpr(i) => {
            collect_od_parts_in_expr(&i.test_expr, out);
            collect_od_parts_in_expr(&i.true_expr, out);
            if let Some(f) = &i.false_expr {
                collect_od_parts_in_expr(f, out);
            }
        }
        Expr::Filter(f) => {
            if let Some(e) = &f.expr {
                collect_od_parts_in_expr(e, out);
            }
        }
        Expr::List(l) => l
            .items
            .iter()
            .for_each(|e| collect_od_parts_in_expr(e, out)),
        _ => {}
    }
}

fn collect_od_parts_in_stmts<'a>(stmts: &[Stmt<'a>], out: &mut Vec<String>) {
    for stmt in stmts {
        match stmt {
            Stmt::Template(t) => collect_od_parts_in_stmts(&t.children, out),
            Stmt::EmitExpr(e) => collect_od_parts_in_expr(&e.expr, out),
            Stmt::IfCond(c) => {
                collect_od_parts_in_stmts(&c.true_body, out);
                collect_od_parts_in_stmts(&c.false_body, out);
            }
            Stmt::ForLoop(f) => {
                collect_od_parts_in_stmts(&f.body, out);
                collect_od_parts_in_stmts(&f.else_body, out);
            }
            Stmt::WithBlock(w) => collect_od_parts_in_stmts(&w.body, out),
            Stmt::Set(s) => collect_od_parts_in_expr(&s.expr, out),
            Stmt::SetBlock(s) => collect_od_parts_in_stmts(&s.body, out),
            Stmt::Macro(m) => collect_od_parts_in_stmts(&m.body, out),
            Stmt::CallBlock(cb) => collect_od_parts_in_stmts(&cb.macro_decl.body, out),
            Stmt::Block(b) => collect_od_parts_in_stmts(&b.body, out),
            _ => {}
        }
    }
}

pub fn preview_template_part_keys_with_loader(
    name: &str,
    source: &str,
    loader_templates: &BTreeMap<String, String>,
    policy: &ThemeUrlPolicy,
) -> Result<Vec<String>, &'static str> {
    if !source_uses_loader_syntax(source) {
        return super::preview::preview_template_part_keys_with_theme_urls(name, source, policy);
    }
    let mut keys = Vec::new();
    let mut visited = BTreeSet::new();
    let mut queue = vec![(name.to_owned(), source.to_owned())];
    while let Some((cur_name, cur_src)) = queue.pop() {
        if !visited.insert(cur_name.clone()) || visited.len() > 64 {
            continue;
        }
        let ast = parse(&cur_src, &cur_name, SyntaxConfig::default())
            .map_err(|_| "Cú pháp template MiniJinja không hợp lệ.")?;
        let slice = std::slice::from_ref(&ast);
        collect_od_parts_in_stmts(slice, &mut keys);
        let mut refs = Vec::new();
        collect_refs_in_stmts(slice, &mut refs)?;
        for target in refs {
            if !visited.contains(&target)
                && let Some(target_src) = loader_templates.get(&target)
            {
                queue.push((target, target_src.clone()));
            }
        }
    }
    Ok(keys)
}

pub(super) fn install_full_document_slot_functions(env: &mut Environment<'_>) {
    let head_calls = Arc::new(AtomicUsize::new(0));
    let footer_calls = Arc::new(AtomicUsize::new(0));
    env.add_function("od_head", move || -> Result<Value, minijinja::Error> {
        if head_calls.fetch_add(1, Ordering::SeqCst) >= 1 {
            return Err(minijinja::Error::new(
                minijinja::ErrorKind::InvalidOperation,
                "od_head() may only be called once",
            ));
        }
        Ok(Value::from_safe_string(FULL_HEAD_MARKER.to_owned()))
    });
    env.add_function("od_footer", move || -> Result<Value, minijinja::Error> {
        if footer_calls.fetch_add(1, Ordering::SeqCst) >= 1 {
            return Err(minijinja::Error::new(
                minijinja::ErrorKind::InvalidOperation,
                "od_footer() may only be called once",
            ));
        }
        Ok(Value::from_safe_string(FULL_FOOTER_MARKER.to_owned()))
    });
}

fn check_no_forbidden_markers(src: &str) -> Result<(), &'static str> {
    if src.len() > MAX_RENDERED_HTML_BYTES {
        return Err("The template or part exceeds 8 MiB.");
    }
    if super::super::css_trust::contains_forbidden_internal_marker(src) {
        return Err("Theme HTML chứa marker nội bộ bị cấm.");
    }
    Ok(())
}

pub(crate) fn validate_and_build_loader_composition(
    root_name: &str,
    root_source: &str,
    parts: &BTreeMap<String, String>,
    loader_templates: &BTreeMap<String, String>,
    kind: TemplateContentKind,
    _policy: &ThemeUrlPolicy,
    _is_taxonomy_template: bool,
) -> Result<CompiledTemplateComposition, &'static str> {
    check_no_forbidden_markers(root_source)?;
    let mut theme_files = loader_templates.clone();
    for (k, v) in loader_templates {
        check_no_forbidden_markers(v)?;
        let _ = k;
    }
    theme_files.insert(root_name.to_owned(), root_source.to_owned());
    let mut part_files = BTreeMap::new();
    for (k, v) in parts {
        check_no_forbidden_markers(v)?;
        let p_name = format!("__part/{k}.html");
        part_files.insert(k.clone(), p_name.clone());
        theme_files.insert(p_name, v.clone());
    }

    for (tpl_name, tpl_src) in &theme_files {
        let ast = parse(tpl_src, tpl_name, SyntaxConfig::default())
            .map_err(|_| "Cú pháp template MiniJinja không hợp lệ.")?;
        let mut refs = Vec::new();
        collect_refs_in_stmts(std::slice::from_ref(&ast), &mut refs)?;
        for target in refs {
            if !theme_files.contains_key(&target) {
                let allow_plugin_base = tpl_name.starts_with("templates/plugins/")
                    && !target.starts_with("layouts/")
                    && !target.starts_with("partials/")
                    && !target.starts_with("macros/")
                    && !target.starts_with("__part/");
                if !allow_plugin_base {
                    return Err(
                        "An inherited or loaded template (extends/include/import) does not exist in the theme.",
                    );
                }
            }
        }
        if !tpl_src.trim().is_empty() {
            super::super::css_trust::validate_trusted_rendered_style_tags(tpl_src)?;
        }
    }

    let mut env = trusted_environment_core();
    install_trusted_loader(&mut env, theme_files.clone());
    for tpl_name in theme_files.keys() {
        env.get_template(tpl_name)
            .map_err(|_| "Could not compile the template with the MiniJinja loader.")?;
    }

    Ok(CompiledTemplateComposition {
        source: root_source.to_owned(),
        name: root_name.to_owned(),
        content_count: usize::from(kind != TemplateContentKind::NonEntry),
        content_kind: kind,
        uses_loader_mode: true,
        theme_files,
        part_files,
        part_expansions: 0,
        max_part_depth: 0,
        uses_related_entries: true,
        uses_recent_posts: true,
        uses_taxonomies: true,
    })
}

#[allow(clippy::too_many_arguments)]
pub fn render_plugin_template_with_cache(
    plugin_id: &str,
    rel_path: &str,
    source: &str,
    combined_digest: &str,
    loader_templates: &BTreeMap<String, String>,
    policy: &ThemeUrlPolicy,
    context: &serde_json::Value,
    slot_html: Option<&str>,
    fmt_cfg: &RenderFormattingConfig,
    budget: &mut super::super::RenderBudget,
    query_bridge: Option<&Arc<dyn super::super::TemplateQueryExecutor>>,
) -> Result<String, &'static str> {
    let target_key = format!("plugin:{plugin_id}:{rel_path}");
    let kind = TemplateContentKind::Index;
    let compiled = ThemeCompositionCache::global().get_or_compile_with_loader(
        combined_digest,
        &target_key,
        source,
        &BTreeMap::new(),
        loader_templates,
        kind,
        policy,
    )?;
    let mj_ctx = super::super::json_to_safe_value(context);
    compiled.render_with_config_budget_and_queries(mj_ctx, slot_html, budget, fmt_cfg, query_bridge)
}

fn generate_preview_nonce() -> Result<String, &'static str> {
    let mut random = [0_u8; 16];
    OsRng
        .try_fill_bytes(&mut random)
        .map_err(|_| "Không tạo được nonce preview.")?;
    let mut nonce = PREVIEW_PART_NONCE_PREFIX.to_owned();
    for byte in random {
        use std::fmt::Write;
        write!(&mut nonce, "{byte:02x}").map_err(|_| "Không tạo được nonce preview.")?;
    }
    Ok(nonce)
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn render_preview_loader_fragment(
    name: &str,
    source: &str,
    context: Value,
    theme_sources: &BTreeMap<String, String>,
    trusted_builder_parts: &BTreeMap<String, String>,
    loader_templates: &BTreeMap<String, String>,
    budget: &mut PreviewCompositionBudget,
    fmt_cfg: &RenderFormattingConfig,
    query_bridge: Option<&Arc<dyn TemplateQueryExecutor>>,
) -> Result<String, &'static str> {
    check_no_forbidden_markers(source)?;
    let mut env = trusted_environment_with_config(fmt_cfg);
    env.set_undefined_behavior(UndefinedBehavior::Lenient);
    install_full_document_slot_functions(&mut env);
    let local_icons = Arc::new(Mutex::new(LocalIconBatch::default()));
    let local_images = Arc::new(Mutex::new(Vec::new()));
    let local_hooks = Arc::new(Mutex::new(Vec::<HookSlotInvocation>::new()));
    let overflowed = Arc::new(std::sync::atomic::AtomicBool::new(false));
    install_icon_function(
        &mut env,
        &budget.icon_nonces,
        &local_icons,
        budget.html_bytes_used,
        &overflowed,
        false,
    );
    install_image_function(
        &mut env,
        &budget.image_nonces,
        &local_images,
        budget.html_bytes_used,
        &overflowed,
    );
    install_hook_function(&mut env, &budget.hook_nonces, &local_hooks);

    let mut loader_files = loader_templates.clone();
    loader_files.insert(name.to_owned(), source.to_owned());
    let mut part_files = BTreeMap::new();
    for (k, v) in theme_sources {
        let p_name = format!("__part/{k}.html");
        part_files.insert(k.clone(), p_name.clone());
        loader_files.insert(p_name, v.clone());
    }
    install_trusted_loader(&mut env, loader_files);

    let nonces = Arc::new(Mutex::new(BTreeMap::<String, String>::new()));
    let owned_builder: BTreeMap<String, String> = trusted_builder_parts.clone();
    let main_html = owned_builder.get("__od_main").cloned();
    let nonces_c = nonces.clone();
    let content_calls = Arc::new(AtomicUsize::new(0));
    env.add_function("od_content", move || -> Result<Value, minijinja::Error> {
        if content_calls.fetch_add(1, Ordering::SeqCst) >= 1 {
            return Err(minijinja::Error::new(
                minijinja::ErrorKind::InvalidOperation,
                "od_content() may only be called once",
            ));
        }
        let Some(ref main_src) = main_html else {
            return Ok(Value::from(""));
        };
        let nonce = generate_preview_nonce()
            .map_err(|msg| minijinja::Error::new(minijinja::ErrorKind::InvalidOperation, msg))?;
        nonces_c
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(nonce.clone(), main_src.clone());
        Ok(Value::from_safe_string(nonce))
    });

    let nonces_p = nonces.clone();
    let part_depth = Arc::new(AtomicUsize::new(0));
    let part_expansions = Arc::new(AtomicUsize::new(budget.expansions));
    let part_expansions_fn = part_expansions.clone();
    let base_expansions = budget.expansions;
    env.add_function(
        "od_part",
        move |state: &minijinja::State,
              key: &str,
              kwargs: minijinja::value::Kwargs|
              -> Result<Value, minijinja::Error> {
            let exp = part_expansions_fn.fetch_add(1, Ordering::SeqCst) + 1;
            if exp > MAX_COMPOSITION_EXPANSIONS {
                return Err(minijinja::Error::new(
                    minijinja::ErrorKind::InvalidOperation,
                    "od_part() max expansions exceeded",
                ));
            }
            if let Some(builder_html) = owned_builder.get(key) {
                if builder_html.len() > MAX_RENDERED_HTML_BYTES {
                    return Err(minijinja::Error::new(
                        minijinja::ErrorKind::InvalidOperation,
                        "HTML part vượt quá giới hạn 8 MiB.",
                    ));
                }
                let nonce = generate_preview_nonce().map_err(|msg| {
                    minijinja::Error::new(minijinja::ErrorKind::InvalidOperation, msg)
                })?;
                nonces_p
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .insert(nonce.clone(), builder_html.clone());
                return Ok(Value::from_safe_string(nonce));
            }
            let tpl_name = part_files.get(key).ok_or_else(|| {
                minijinja::Error::new(
                    minijinja::ErrorKind::TemplateNotFound,
                    format!("od_part refers to a missing part: {key}"),
                )
            })?;
            let depth = part_depth.fetch_add(1, Ordering::SeqCst) + 1;
            if depth > MAX_COMPOSITION_PART_DEPTH {
                part_depth.fetch_sub(1, Ordering::SeqCst);
                return Err(minijinja::Error::new(
                    minijinja::ErrorKind::InvalidOperation,
                    "Độ sâu od_part vượt giới hạn 8.",
                ));
            }
            let mut merged = BTreeMap::new();
            for arg_key in kwargs.args() {
                if let Ok(val) = kwargs.get::<Value>(arg_key) {
                    merged.insert(arg_key.to_string(), val);
                }
            }
            let ctx = collect_part_inherited_context(state, merged);
            let res = state
                .env()
                .get_template(tpl_name)
                .and_then(|t| t.render(ctx));
            part_depth.fetch_sub(1, Ordering::SeqCst);
            res.map(Value::from_safe_string)
        },
    );

    if let Some(qb) = query_bridge {
        qb.clone().install_into(&mut env);
    }
    env.set_fuel(Some(budget.fuel_remaining));
    let captured = env
        .get_template(name)
        .map_err(|_| "Theme template not found in the loader.")?
        .render_captured(context)
        .map_err(|_| {
            if overflowed.load(std::sync::atomic::Ordering::Relaxed) {
                budget.html_bytes_used = MAX_RENDERED_HTML_BYTES + 1;
            }
            "Theme loader rendering failed."
        })?;
    budget.expansions = base_expansions.max(part_expansions.load(Ordering::SeqCst));
    let (consumed, remaining) = captured
        .state()
        .fuel_levels()
        .ok_or("Thiếu bộ theo dõi fuel preview.")?;
    let debited = budget
        .fuel_remaining
        .checked_sub(consumed)
        .ok_or("Fuel preview không hợp lệ.")?;
    if debited == 0 || debited != remaining {
        return Err("Fuel preview không hợp lệ hoặc đã hết.");
    }
    budget.fuel_remaining = debited;
    let shell = captured.output();
    if shell.len() > MAX_RENDERED_HTML_BYTES {
        return Err("HTML render vượt quá giới hạn 8 MiB.");
    }
    super::super::css_trust::validate_trusted_rendered_style_tags(shell)?;

    let recorded = nonces.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let nonce_refs: BTreeMap<String, &str> = recorded
        .iter()
        .map(|(k, v)| (k.clone(), v.as_str()))
        .collect();
    let out = insert_preview_fragments(shell, &nonce_refs)?;
    super::preview::finalize_preview_budget(
        budget,
        &local_icons,
        &local_images,
        &local_hooks,
        &overflowed,
        &nonce_refs,
        shell,
        &out,
    )?;
    if let Some(qb) = query_bridge {
        qb.drain_richtext_nonces(&mut budget.richtext_nonces)?;
    }
    Ok(out)
}
