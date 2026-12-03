use super::{ImagePreview, RobotsPolicy, SeoAuthoring};

pub fn validate_keywords(items: &[String]) -> Result<Vec<String>, String> {
    if items.len() > 5 {
        return Err("At most five focus keywords are allowed.".into());
    }
    let mut out: Vec<String> = Vec::new();
    for item in items {
        let phrase = item.split_whitespace().collect::<Vec<_>>().join(" ");
        if phrase.is_empty() || phrase.chars().count() > 80 || phrase.chars().any(char::is_control)
        {
            return Err("Focus keywords must contain 1–80 plain-text characters.".into());
        }
        if !out
            .iter()
            .any(|s| s.to_lowercase() == phrase.to_lowercase())
        {
            out.push(phrase);
        }
    }
    if serde_json::to_vec(&out).map_err(|e| e.to_string())?.len() > 2048 {
        return Err("Focus keywords exceed 2 KiB.".into());
    }
    Ok(out)
}

pub fn validate_authoring(input: &SeoAuthoring) -> Result<SeoAuthoring, String> {
    if input.robots.noindex.is_some() {
        return Err("Use the existing noindex field for entry restrictions.".into());
    }
    if serde_json::to_vec(&input.robots)
        .map_err(|e| e.to_string())?
        .len()
        > 512
    {
        return Err("Robots policy exceeds 512 bytes.".into());
    }
    Ok(SeoAuthoring {
        focus_keywords: validate_keywords(&input.focus_keywords)?,
        robots: input.robots.clone(),
    })
}

pub fn merge_robots(policies: &[RobotsPolicy]) -> RobotsPolicy {
    let mut result = RobotsPolicy::default();
    for p in policies {
        if p.noindex == Some(true) {
            result.noindex = Some(true);
        }
        if p.nofollow == Some(true) {
            result.nofollow = Some(true);
        }
        if p.nosnippet == Some(true) {
            result.nosnippet = Some(true);
        }
        let rank = |v: ImagePreview| match v {
            ImagePreview::None => 0,
            ImagePreview::Standard => 1,
            ImagePreview::Large => 2,
        };
        if let Some(next) = p.max_image_preview {
            if result
                .max_image_preview
                .is_none_or(|old| rank(next) < rank(old))
            {
                result.max_image_preview = Some(next);
            }
        }
    }
    result
}

pub fn render_robots(policy: &RobotsPolicy, noindex: bool, nofollow: bool) -> String {
    let mut out = vec![
        if noindex || policy.noindex == Some(true) {
            "noindex"
        } else {
            "index"
        }
        .to_string(),
        if nofollow || policy.nofollow == Some(true) {
            "nofollow"
        } else {
            "follow"
        }
        .to_string(),
    ];
    if policy.nosnippet == Some(true) {
        out.push("nosnippet".into());
    }
    if let Some(v) = policy.max_image_preview {
        out.push(format!(
            "max-image-preview:{}",
            match v {
                ImagePreview::None => "none",
                ImagePreview::Standard => "standard",
                ImagePreview::Large => "large",
            }
        ));
    }
    out.join(",")
}
