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
