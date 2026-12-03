use std::collections::BTreeMap;

pub fn validate_template(input: &str, scope: &str) -> Result<(), String> {
    if input.chars().count() > 512
        || input.chars().any(char::is_control)
        || input.contains(['<', '>'])
    {
        return Err("SEO templates require at most 512 plain-text characters.".into());
    }
    let mut rest = input;
    while let Some(open) = rest.find('{') {
        if rest[..open].contains('}') {
            return Err("Malformed SEO template token.".into());
        }
        let after = &rest[open + 1..];
        let close = after.find('}').ok_or("Unclosed SEO template token.")?;
        let key = &after[..close];
        if !matches!(
            key,
            "title" | "site_name" | "excerpt" | "type_name" | "term_name" | "page"
        ) || (key == "term_name" && scope != "taxonomy")
        {
            return Err(format!("Unsupported SEO template token: {key}"));
        }
        rest = &after[close + 1..];
    }
    if rest.contains('}') {
        return Err("Malformed SEO template token.".into());
    }
    Ok(())
}

pub fn expand_template(
    input: &str,
    scope: &str,
    values: &BTreeMap<String, String>,
    limit: usize,
) -> Result<(String, bool), String> {
    validate_template(input, scope)?;
    let mut result = String::new();
    let mut rest = input;
    while let Some(open) = rest.find('{') {
        result.push_str(&rest[..open]);
        let after = &rest[open + 1..];
        let close = after.find('}').ok_or("Unclosed SEO template token.")?;
        result.push_str(
            values
                .get(&after[..close])
                .map(String::as_str)
                .unwrap_or(""),
        );
        rest = &after[close + 1..];
    }
    result.push_str(rest);
    let cleaned = result.split_whitespace().collect::<Vec<_>>().join(" ");
    let cleaned =
        cleaned.trim_matches(|c: char| c.is_whitespace() || matches!(c, '|' | '—' | '–' | '-'));
    Ok((
        cleaned.chars().take(limit).collect(),
        cleaned.chars().count() > limit,
    ))
}
