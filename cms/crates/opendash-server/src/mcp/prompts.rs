use serde_json::{Value, json};

pub fn list_prompts_json() -> Value {
    json!({
        "prompts": [
            {
                "name": "build_new_website",
                "description": "Guide the AI to build a complete, responsive OpenDash website from Theme Patterns and Design Tokens (draft-first).",
                "arguments": [
                    { "name": "goal", "description": "Website topic, business type, or desired pages", "required": true }
                ]
            },
            {
                "name": "edit_page_section",
                "description": "Safely inspect a page outline and patch only the target block(s) without overwriting the rest of the page.",
                "arguments": [
                    { "name": "page_id", "description": "Numeric ID of the page", "required": true },
                    { "name": "instruction", "description": "What to change", "required": true }
                ]
            },
            {
                "name": "write_seo_post",
                "description": "Draft a blog post with taxonomy terms, excerpt, and SEO metadata.",
                "arguments": [
                    { "name": "topic", "description": "Post topic", "required": true }
                ]
            },
            {
                "name": "translate_site_content",
                "description": "Create or update localized translations for entries when multilingual mode is enabled.",
                "arguments": [
                    { "name": "target_locale", "description": "Target locale code (e.g. en, vi)", "required": true }
                ]
            },
            {
                "name": "audit_site_health",
                "description": "Inspect site overview, drafts, missing SEO, and system diagnostics.",
                "arguments": []
            },
            {
                "name": "create_new_theme",
                "description": "Author a brand-new V1 folder theme from scratch, validate it, and preview it before activation.",
                "arguments": [
                    { "name": "slug", "description": "New theme slug (lowercase kebab-case)", "required": true },
                    { "name": "style_goal", "description": "Visual style, layout, and target website niche", "required": true }
                ]
            },
            {
                "name": "customize_existing_theme",
                "description": "Safely fork an existing or built-in theme, customize its templates/styles/blocks/functions.js, and preview before activating.",
                "arguments": [
                    { "name": "source_slug", "description": "Existing theme slug to fork (e.g. opendash-starter)", "required": true },
                    { "name": "new_slug", "description": "Target forked theme slug", "required": true },
                    { "name": "changes", "description": "Requested visual or functional customizations", "required": true }
                ]
            }
        ]
    })
}

pub fn get_prompt_json(name: &str, args: &Value) -> Result<Value, String> {
    let text = match name {
        "build_new_website" => {
            let goal = args
                .get("goal")
                .and_then(Value::as_str)
                .unwrap_or("a modern website");
            format!(
                "Build {goal} on OpenDash CMS.\n\
                 1. Call `site_overview`, `list_patterns`, and `list_blocks` first.\n\
                 2. Compose pages using `compose_page_from_patterns` (never invent raw HTML/CSS).\n\
                 3. Keep new entries as `draft` and call `preview_page` so the owner can review.\n\
                 4. Configure `update_design_tokens` / `update_theme_options`, `manage_menu`, and `update_reading_settings`."
            )
        }
        "edit_page_section" => {
            let page_id = args
                .get("page_id")
                .and_then(Value::as_i64)
                .map(|v| v.to_string())
                .unwrap_or_else(|| "<page_id>".to_string());
            let instruction = args
                .get("instruction")
                .and_then(Value::as_str)
                .unwrap_or("update the requested section");
            format!(
                "Edit page {page_id}: {instruction}.\n\
                 1. Call `get_page_outline` to locate the exact `node_id`.\n\
                 2. Call `patch_page_blocks` with `If-Match` version to update only the target block.\n\
                 3. Call `preview_page` to verify the rendered HTML."
            )
        }
        "write_seo_post" => {
            let topic = args
                .get("topic")
                .and_then(Value::as_str)
                .unwrap_or("a helpful article");
            format!(
                "Write a blog post about: {topic}.\n\
                 1. Call `create_entry` (saved as `draft` by default).\n\
                 2. Call `get_seo_context`, then `analyze_seo` and `propose_seo_changes` for human review. Proposals do not save or publish content. Direct `update_seo` preserves omitted fields and requires allow_public_update:true for live content.\n\
                 3. Share the preview link with the user."
            )
        }
        "translate_site_content" => {
            let locale = args
                .get("target_locale")
                .and_then(Value::as_str)
                .unwrap_or("en");
            format!(
                "Translate site content to locale '{locale}'.\n\
                 1. Call `site_overview` to verify enabled locales.\n\
                 2. Call `list_entries` and create/update draft translations."
            )
        }
        "audit_site_health" => "Audit site health:\n\
             1. Call `site_overview` and `diagnostics_get`.\n\
             2. Call `list_entries` for `page` and `post` to report drafts and missing SEO."
            .to_string(),
        "create_new_theme" => {
            let slug = args
                .get("slug")
                .and_then(Value::as_str)
                .unwrap_or("custom-theme");
            let style = args
                .get("style_goal")
                .and_then(Value::as_str)
                .unwrap_or("clean modern blog and landing site");
            format!(
                "Create a new OpenDash V1 folder theme '{slug}' ({style}).\n\
                 1. Read `opendash://schemas/theme` and `opendash://docs/ai`.\n\
                 2. Call `create_theme` with slug '{slug}'.\n\
                 3. Use `write_theme_files` to author `theme.json` (`manifest_version: 1`, declare `\"functions\": {{}}` if adding `functions.js`), full HTML templates (`<!doctype html>` with `od_head()`, `od_part()`, `od_footer()`, `<main><!-- od:layout {{\"key\":\"main\"}} -->...<!-- /od:layout --></main>`), `assets/style.css`, `blocks/*/`, `patterns/*/`, and optional `functions.js`.\n\
                 4. Run `validate_theme` and `preview_theme_route` (e.g. `/`) until diagnostics are empty, then ask the owner before calling `activate_theme`."
            )
        }
        "customize_existing_theme" => {
            let src = args
                .get("source_slug")
                .and_then(Value::as_str)
                .unwrap_or("opendash-starter");
            let dst = args
                .get("new_slug")
                .and_then(Value::as_str)
                .unwrap_or("custom-fork");
            let changes = args
                .get("changes")
                .and_then(Value::as_str)
                .unwrap_or("apply visual updates");
            format!(
                "Customize theme '{src}' as '{dst}': {changes}.\n\
                 1. Call `fork_theme` from '{src}' to '{dst}' (never edit built-in themes directly).\n\
                 2. Call `list_theme_files` and `read_theme_file` to inspect existing templates/styles/functions.js.\n\
                 3. Apply edits via `write_theme_file` or `write_theme_files`.\n\
                 4. Run `validate_theme` and `preview_theme_route` on `/` and key routes before asking the owner to activate '{dst}'."
            )
        }
        _ => return Err(format!("Unknown prompt: {name}")),
    };

    Ok(json!({
        "messages": [
            {
                "role": "user",
                "content": {
                    "type": "text",
                    "text": text
                }
            }
        ]
    }))
}
