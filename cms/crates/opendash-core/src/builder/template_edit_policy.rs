use super::*;
use crate::{
    block_schema::RegisteredBlockSchema, registry::RegistryCatalog, theme::TemplateCandidateKind,
};
use serde::{Deserialize, Serialize};

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn part_capabilities_do_not_impersonate_routes_and_caller_denies_win() {
        let ctx = BuilderContextTarget::Part {
            part_key: "article-meta".into(),
            data_context: "entry".into(),
            caller_tokens: vec!["single".into(), "single:post".into()],
        };
        assert!(ctx.matches_token("part_entry"));
        assert!(ctx.matches_token("part:article-meta"));
        assert!(!ctx.matches_token("single"));
        assert!(!ctx.allows_contexts(Some(&["part_entry".into(), "!single:post".into()])));
        assert!(ctx.allows_contexts(Some(&["part_entry".into(), "!page".into()])));
    }
    #[test]
    fn policy_requires_main_slot_but_forbids_slots_in_shared_parts() {
        let entry = TemplateEditPolicy::for_target(TemplateCandidateKind::Single, "entry");
        assert_eq!(entry.entry_content_rule, "required_or_entry_block");
        assert_eq!(
            TemplateEditPolicy::for_target(TemplateCandidateKind::Part, "entry").entry_content_rule,
            "forbidden"
        );
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TemplateEditIssue {
    pub code: String,
    pub node_id: Option<String>,
    pub field_path: Option<String>,
    pub blocking: bool,
    pub message_key: String,
    pub message_params: Vec<String>,
}
impl TemplateEditIssue {
    pub fn blocking(code: &str, node: Option<&str>, message: impl Into<String>) -> Self {
        Self {
            code: code.into(),
            node_id: node.map(str::to_owned),
            field_path: None,
            blocking: true,
            message_key: message.into(),
            message_params: Vec::new(),
        }
    }
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TemplateEditPolicy {
    pub version: u8,
    pub data_context: String,
    pub entry_content_rule: String,
    pub allowed_root_tags: Vec<String>,
    pub max_depth: usize,
    pub max_nodes: usize,
    pub max_bytes: usize,
}
impl TemplateEditPolicy {
    pub fn for_target(kind: TemplateCandidateKind, role: &str) -> Self {
        use TemplateCandidateKind as K;
        Self {
            version: 1,
            data_context: role.into(),
            entry_content_rule: if matches!(
                kind,
                K::Single | K::SingleCustom | K::Singular | K::Page | K::PageLayout
            ) {
                "required_or_entry_block"
            } else {
                "forbidden"
            }
            .into(),
            allowed_root_tags: vec!["section".into()],
            max_depth: 8,
            max_nodes: 512,
            max_bytes: MAX_BUILDER_JSON_BYTES,
        }
    }
}
pub fn validate_template_edit(
    doc: &BuilderDocument,
    policy: &TemplateEditPolicy,
    catalog: &RegistryCatalog<RegisteredBlockSchema>,
    ctx: &BuilderContextTarget,
    previous: Option<&BuilderDocument>,
) -> Vec<TemplateEditIssue> {
    validate_template_edit_with_html_policy(doc, policy, catalog, ctx, previous, false)
}

pub fn validate_template_edit_with_html_policy(
    doc: &BuilderDocument,
    policy: &TemplateEditPolicy,
    catalog: &RegistryCatalog<RegisteredBlockSchema>,
    ctx: &BuilderContextTarget,
    previous: Option<&BuilderDocument>,
    allow_unfiltered_html: bool,
) -> Vec<TemplateEditIssue> {
    fn slots(nodes: &[BlockNode], out: &mut Vec<String>) {
        for n in nodes {
            if n.block_id == "core/entry-content" {
                out.push(n.id.clone());
            }
            if n.block_id != "core/loop-item" {
                slots(&n.children, out);
            }
        }
    }
    let mut issues = Vec::new();
    if let Err(e) =
        doc.validate_for_save_with_html_policy(catalog, ctx, previous, allow_unfiltered_html)
    {
        issues.push(TemplateEditIssue::blocking(
            "template_document_invalid",
            None,
            e.to_string(),
        ));
    }
    fn body_aliases(nodes: &[BlockNode], issues: &mut Vec<TemplateEditIssue>) {
        for node in nodes {
            if node.block_id == "core/entry-field"
                && matches!(
                    node.props
                        .get("field_key")
                        .and_then(serde_json::Value::as_str),
                    Some("body" | "content")
                )
            {
                issues.push(TemplateEditIssue::blocking(
                    "template_body_field_forbidden",
                    Some(&node.id),
                    "Use the Entry Content block for the entry body.",
                ));
            }
            body_aliases(&node.children, issues);
        }
    }
    body_aliases(&doc.blocks, &mut issues);
    let mut ids = Vec::new();
    slots(&doc.blocks, &mut ids);
    let valid = match policy.entry_content_rule.as_str() {
        "required_or_entry_block" => ids.len() == 1,
        "optional_max_one" => ids.len() <= 1,
        _ => ids.is_empty(),
    };
    if !valid {
        issues.push(TemplateEditIssue::blocking(
            "template_content_slot_invalid",
            ids.first().map(String::as_str),
            "The content block does not match this template.",
        ));
    }
    issues
}
