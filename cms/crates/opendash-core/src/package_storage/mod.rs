//! Pure identity and filesystem-relative location contracts. No I/O or SQL.
use serde::{Deserialize, Serialize};

#[cfg(test)]
mod tests;

pub fn valid_package_slug(slug: &str) -> bool {
    !slug.is_empty()
        && slug.len() <= 64
        && slug
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'-' | b'_'))
        && !matches!(slug, "revisions" | "archives")
        && crate::backup::validate_safe_relative_key(slug).is_ok()
}

pub fn readable_stem(filename: &str, fallback: &str) -> String {
    let leaf = filename.rsplit(['/', '\\']).next().unwrap_or("");
    let stem = leaf.rsplit_once('.').map_or(leaf, |(stem, _)| stem);
    let mut out = String::new();
    for c in stem.chars().flat_map(char::to_lowercase) {
        let c = match c {
            'à' | 'á' | 'ả' | 'ã' | 'ạ' | 'ă' | 'ằ' | 'ắ' | 'ẳ' | 'ẵ' | 'ặ' | 'â' | 'ầ' | 'ấ'
            | 'ẩ' | 'ẫ' | 'ậ' => 'a',
            'è' | 'é' | 'ẻ' | 'ẽ' | 'ẹ' | 'ê' | 'ề' | 'ế' | 'ể' | 'ễ' | 'ệ' => {
                'e'
            }
            'ì' | 'í' | 'ỉ' | 'ĩ' | 'ị' => 'i',
            'ò' | 'ó' | 'ỏ' | 'õ' | 'ọ' | 'ô' | 'ồ' | 'ố' | 'ổ' | 'ỗ' | 'ộ' | 'ơ' | 'ờ' | 'ớ'
            | 'ở' | 'ỡ' | 'ợ' => 'o',
            'ù' | 'ú' | 'ủ' | 'ũ' | 'ụ' | 'ư' | 'ừ' | 'ứ' | 'ử' | 'ữ' | 'ự' => {
                'u'
            }
            'ỳ' | 'ý' | 'ỷ' | 'ỹ' | 'ỵ' => 'y',
            'đ' => 'd',
            c => c,
        };
        if c.is_ascii_lowercase() || c.is_ascii_digit() {
            out.push(c);
        } else if !out.is_empty() && !out.ends_with('-') {
            out.push('-');
        }
        if out.len() >= 80 {
            break;
        }
    }
    let mut out = out.trim_matches('-').to_owned();
    if out.is_empty() {
        out = fallback.to_owned();
    }
    if crate::backup::validate_safe_relative_key(&out).is_err() {
        out = format!("{fallback}-{out}");
        out.truncate(80);
    }
    out
}

pub fn package_slug(id: &str) -> String {
    let mut slug = readable_stem(&id.replace(['/', '.'], "-"), "package");
    slug.truncate(48);
    if !valid_package_slug(&slug) {
        slug = format!("package-{slug}");
    }
    slug
}

pub fn id_key(id: &str) -> String {
    id.as_bytes().iter().map(|b| format!("{b:02x}")).collect()
}

pub fn decode_id_key(key: &str) -> Result<String, &'static str> {
    if key.is_empty()
        || key.len() > 512
        || !key.len().is_multiple_of(2)
        || !key
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    {
        return Err("Invalid encoded package identity");
    }
    let bytes: Result<Vec<u8>, _> = (0..key.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&key[i..i + 2], 16))
        .collect();
    let id = String::from_utf8(bytes.map_err(|_| "Invalid identity")?)
        .map_err(|_| "Invalid UTF-8 identity")?;
    crate::id::validate_package_id(&id)?;
    Ok(id)
}

pub fn validate_calendar_path(path: &str) -> Result<(), &'static str> {
    crate::backup::validate_safe_relative_key(path)?;
    let parts: Vec<_> = path.split('/').collect();
    if parts.len() != 3
        || parts[0].len() != 4
        || !parts[0].bytes().all(|b| b.is_ascii_digit())
        || parts[0] == "0000"
        || !matches!(
            parts[1],
            "01" | "02" | "03" | "04" | "05" | "06" | "07" | "08" | "09" | "10" | "11" | "12"
        )
        || !parts[2]
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'-' | b'.'))
    {
        return Err("Invalid calendar media path");
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MediaLocation {
    pub original_relative_path: String,
    pub thumbnail_relative_path: Option<String>,
}

impl MediaLocation {
    pub fn new(original: String, thumbnail: Option<String>) -> Result<Self, &'static str> {
        validate_calendar_path(&original)?;
        if let Some(ref thumb) = thumbnail {
            validate_calendar_path(thumb)?;
            let base = original.rsplit_once('.').ok_or("Missing extension")?.0;
            if thumb != &format!("{base}-thumbnail.png") {
                return Err("Thumbnail must share the asset base");
            }
        }
        Ok(Self {
            original_relative_path: original,
            thumbnail_relative_path: thumbnail,
        })
    }
    pub fn variant(&self, spec: &str, ext: &str) -> Result<String, &'static str> {
        if crate::media::MediaVariantSpec::parse(spec).is_none()
            || crate::media::MediaVariantFormat::parse_extension(ext).is_none()
        {
            return Err("Invalid derivative");
        }
        let base = self
            .original_relative_path
            .rsplit_once('.')
            .ok_or("Missing extension")?
            .0;
        Ok(format!("{base}-{spec}.{ext}"))
    }
    pub fn with_extension(&self, ext: &str) -> Result<Self, &'static str> {
        if !matches!(ext, "jpg" | "png" | "webp" | "mp4") {
            return Err("Invalid extension");
        }
        let base = self
            .original_relative_path
            .rsplit_once('.')
            .ok_or("Missing extension")?
            .0;
        Self::new(
            format!("{base}.{ext}"),
            self.thumbnail_relative_path.clone(),
        )
    }
}

/// A readable theme asset URL uses the registered folder and an allowed asset file path.
pub fn parse_readable_theme_asset_path(path: &str) -> Option<(&str, &str)> {
    let (slug, asset) = path.strip_prefix("/themes/")?.split_once('/')?;
    (valid_package_slug(slug) && valid_readable_theme_asset_key(asset)).then_some((slug, asset))
}

pub fn readable_theme_asset_url(slug: &str, asset: &str) -> Option<String> {
    (valid_package_slug(slug) && valid_readable_theme_asset_key(asset))
        .then(|| format!("/themes/{slug}/{asset}"))
}

fn valid_readable_theme_asset_key(asset: &str) -> bool {
    crate::theme::valid_theme_asset_path(asset)
        && crate::backup::validate_safe_relative_key(asset).is_ok()
}

/// Exact local package URL emitted by earlier renderers, including its immutable digest.
pub fn valid_current_theme_asset_url(url: &str) -> bool {
    let Some(rest) = url.strip_prefix("/theme/package/") else {
        return false;
    };
    let Some((key, path)) = rest.split_once('/') else {
        return false;
    };
    let Some((path, query)) = path.split_once('?') else {
        return false;
    };
    let Some(digest) = query.strip_prefix("v=") else {
        return false;
    };
    decode_id_key(key).is_ok()
        && crate::theme::valid_theme_asset_path(path)
        && crate::backup::validate_safe_relative_key(path).is_ok()
        && crate::backup::is_valid_sha256_hex(digest)
}
