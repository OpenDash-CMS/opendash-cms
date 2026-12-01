use opendash_core::builder::TemplateEditIssue;

pub(super) fn bounded_issues(mut issues: Vec<TemplateEditIssue>) -> (Vec<TemplateEditIssue>, bool) {
    let mut truncated = issues.len() > 100;
    issues.truncate(100);
    fn bound(value: &mut String, limit: usize, truncated: &mut bool) {
        if value.chars().count() > limit {
            *value = value.chars().take(limit).collect();
            *truncated = true;
        }
    }
    for issue in &mut issues {
        bound(&mut issue.code, 128, &mut truncated);
        bound(&mut issue.message_key, 2048, &mut truncated);
        if let Some(id) = &mut issue.node_id {
            bound(id, 64, &mut truncated);
        }
        if let Some(path) = &mut issue.field_path {
            bound(path, 256, &mut truncated);
        }
        truncated |= issue.message_params.len() > 16;
        issue.message_params.truncate(16);
        for param in &mut issue.message_params {
            bound(param, 256, &mut truncated);
        }
    }
    (issues, truncated)
}
