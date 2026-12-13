//! Host-only declarations. Decode before a JSON map can discard duplicate keys.
use super::{CustomThemeIcon, metadata, sanitize_custom_svg_icon, valid_custom_icon_name};
use serde::Deserialize;
use std::collections::BTreeMap;

#[derive(Deserialize)]
struct Manifest {
    id: String,
    #[serde(default)]
    manifest_schema: u32,
    #[serde(default, deserialize_with = "rows")]
    ui_icons: Option<Vec<Row>>,
}

fn rows<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<Vec<Row>>, D::Error> {
    Vec::deserialize(d).map(Some)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Row {
    name: String,
    svg: String,
    #[serde(default)]
    metadata: metadata::Metadata,
}

pub fn valid_saved_key(key: &str) -> bool {
    key.strip_prefix("p-")
        .and_then(|s| s.split_once('-'))
        .is_some_and(|(hash, name)| {
            hash.len() == 24
                && hash
                    .bytes()
                    .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
                && valid_custom_icon_name(name)
                && valid_custom_icon_name(key)
        })
}

pub type Declarations = BTreeMap<String, CustomThemeIcon>;
pub fn parse(bytes: &[u8]) -> Result<(String, Declarations), &'static str> {
    let m: Manifest = serde_json::from_slice(bytes)
        .map_err(|_| "Invalid plugin manifest or duplicate ui_icons field.")?;
    let mut icons = Declarations::new();
    let Some(rows) = m.ui_icons else {
        return Ok((m.id, icons));
    };
    if m.manifest_schema != 4 || rows.len() > 16 {
        return Err("ui_icons requires schema 4 and at most 16 icons.");
    }
    crate::id::validate_package_id(&m.id)?;
    let mut total = 0;
    for row in rows {
        total += row.svg.len();
        if row.svg.len() > 8192
            || total > 32768
            || row.name.len() > 37
            || !metadata::valid(&row.metadata)
        {
            return Err("Invalid plugin icon metadata, name or SVG size.");
        }
        let mut icon = sanitize_custom_svg_icon(&row.name, &row.svg)?;
        icon.metadata = row.metadata;
        if icons.insert(row.name, icon).is_some() {
            return Err("Duplicate plugin icon name.");
        }
    }
    Ok((m.id, icons))
}

#[cfg(test)]
mod tests {
    use super::*;
    const ROW: &str = r#"{"name":"box","svg":"<svg viewBox=\"0 0 24 24\"><path d=\"M2 2L8 8\"/></svg>","metadata":{"label":{"en":"Box"}}}"#;
    #[test]
    fn raw_keys_and_limits() {
        let input = format!(r#"{{"id":"shop","manifest_schema":4,"ui_icons":[{ROW}]}}"#);
        assert_eq!(
            parse(input.as_bytes()).unwrap().1["box"].metadata.label["en"],
            "Box"
        );
        for bad in [
            input.replace("ui_icons\"", "ui_icons\":[],\"ui_icons\""),
            input.replace("\"name\"", r#""name":"other","name""#),
            input.replace("\"en\"", r#""en":"A","\u0065n""#),
            input.replace("\"label\"", r#""label":{},"label""#),
            input.replace(ROW, &format!("{ROW},{ROW}")),
            input.replace("[{", "[{\"extra\":true,"),
            input.replace("schema\":4", "schema\":3"),
            input.replace("<path", "<script"),
            input.replace("box", &"a".repeat(38)),
            input.replace("<svg", &format!("{}<svg", " ".repeat(8192))),
            input.replace("Box", "<bad>"),
            input.replace(&format!("[{ROW}]"), "null"),
        ] {
            assert!(parse(bad.as_bytes()).is_err(), "{bad}");
        }
        assert!(valid_saved_key(&format!(
            "p-{}-{}",
            "a".repeat(24),
            "x".repeat(37)
        )));
        assert!(!valid_saved_key("p-not-a-key"));
    }
}
