//! One bounded direct-package read, independent of the number of rendered blocks.
use crate::error::ApiResult;
use opendash_core::icons::{self, CustomThemeIcon, plugin};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, serde::Serialize)]
pub struct Contribution {
    pub owner_id: String,
    pub local_name: String,
    pub icon: CustomThemeIcon,
}
#[derive(Debug, Default, serde::Serialize)]
pub struct Projection {
    pub items: BTreeMap<String, Contribution>,
    pub partial: bool,
}

pub async fn load(
    conn: &mut sqlx::SqliteConnection,
    theme: &plugin::Declarations,
) -> ApiResult<Projection> {
    let candidates: Vec<(String, Vec<u8>)> = sqlx::query_as(
        "SELECT i.package_id, substr(CAST(i.manifest_json AS BLOB),1,65537)
         FROM installed_packages i JOIN plugins p ON p.id=i.package_id
           AND p.active_revision_id=i.install_generation
         WHERE i.kind='plugin' AND i.availability='ready' AND p.enabled=1
           AND (SELECT format FROM site_storage_layout WHERE id=1)=2
         ORDER BY i.package_id COLLATE BINARY LIMIT 129",
    )
    .fetch_all(conn)
    .await?;
    Ok(resolve(candidates, theme, |owner| {
        format!("{:x}", Sha256::digest(owner.as_bytes()))[..24].to_owned()
    }))
}

fn resolve(
    candidates: Vec<(String, Vec<u8>)>,
    theme: &plugin::Declarations,
    hash: impl Fn(&str) -> String,
) -> Projection {
    let suppressed = || Projection {
        partial: true,
        ..Default::default()
    };
    if candidates.len() > 128 {
        return suppressed();
    }
    let mut result = Projection::default();
    let mut providers = Vec::new();
    let mut seen = BTreeSet::new();
    let mut conflicts = BTreeSet::new();
    for (owner, raw) in candidates {
        if raw.len() > 65536 {
            result.partial = true;
            continue;
        }
        let Ok((id, icons)) = plugin::parse(&raw) else {
            result.partial = true;
            continue;
        };
        if id != owner {
            result.partial = true;
            continue;
        }
        if icons.is_empty() {
            continue;
        }
        if providers.len() == 64 {
            return suppressed();
        }
        let prefix = hash(&owner);
        let mut entries = Vec::new();
        for (local_name, mut icon) in icons {
            icon.name = format!("p-{prefix}-{local_name}");
            if !plugin::valid_saved_key(&icon.name) {
                return suppressed();
            }
            if !seen.insert(icon.name.clone()) {
                conflicts.insert(icon.name.clone());
                result.partial = true;
            }
            entries.push(Contribution {
                owner_id: owner.clone(),
                local_name,
                icon,
            });
        }
        providers.push(entries);
    }
    let mut bytes = 0;
    for mut entries in providers {
        entries.retain(|item| {
            let key = &item.icon.name;
            !conflicts.contains(key)
                && !theme.contains_key(key)
                && icons::lookup_core_icon_paths(key).is_none()
        });
        bytes += entries.iter().map(|e| svg_bytes(&e.icon)).sum::<usize>();
        if result.items.len() + entries.len() > 256 || bytes > 1048576 {
            result.partial = true;
            break;
        }
        for item in entries {
            result.items.insert(item.icon.name.clone(), item);
        }
    }
    result
}

fn svg_bytes(icon: &CustomThemeIcon) -> usize {
    r#"<svg viewBox=""></svg>"#.len() + icon.view_box.len() + icon.inner_svg.len()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn row(i: usize, n: usize) -> (String, Vec<u8>) {
        let id = format!("provider-{i:03}");
        let icons=(0..n).map(|j|serde_json::json!({"name":format!("box-{j}"),"svg":r#"<svg viewBox="0 0 24 24"><path d="M2 2L8 8"/></svg>"#})).collect::<Vec<_>>();
        (
            id.clone(),
            serde_json::to_vec(&serde_json::json!({"id":id,"manifest_schema":4,"ui_icons":icons}))
                .unwrap(),
        )
    }
    fn project(rows: Vec<(String, Vec<u8>)>) -> Projection {
        resolve(rows, &Default::default(), |id| {
            format!("{:x}", Sha256::digest(id.as_bytes()))[..24].to_owned()
        })
    }
    fn sized(i: usize, sizes: &[usize]) -> (String, Vec<u8>) {
        let id = format!("provider-{i:03}");
        let icons = sizes
            .iter()
            .enumerate()
            .map(|(index, bytes)| {
                let mut svg = r#"<svg viewBox="0 0 24 24"><path d="M1 2"/></svg>"#.to_string();
                svg = svg.replace("M1 2", &format!("M1 2{}", "0".repeat(bytes - svg.len())));
                serde_json::json!({"name":format!("a-{index}"),"svg":svg})
            })
            .collect::<Vec<_>>();
        (
            id.clone(),
            serde_json::to_vec(&serde_json::json!({"id":id,"manifest_schema":4,"ui_icons":icons}))
                .unwrap(),
        )
    }
    #[test]
    fn input_and_sanitized_byte_limits() {
        for n in [8191, 8192, 8193] {
            assert_eq!(project(vec![sized(0, &[n])]).partial, n > 8192);
        }
        for n in [4095, 4096, 4097] {
            let mut sizes = [4096; 8];
            sizes[0] = n;
            assert_eq!(project(vec![sized(0, &sizes)]).partial, n > 4096);
            let mut rows = (0..31).map(|i| sized(i, &[8192; 4])).collect::<Vec<_>>();
            rows.push(sized(31, &[8192, 8192, 8192, 4096]));
            rows.push(sized(32, &[n]));
            let result = project(rows);
            assert_eq!(result.partial, n > 4096);
            assert_eq!(result.items.len(), if n > 4096 { 128 } else { 129 });
        }
        assert!(project(vec![row(0, 17)]).partial);
        let (id, bytes) = row(0, 1);
        let raw = String::from_utf8(bytes)
            .unwrap()
            .replace("\"ui_icons\":", "\"ui_icons\":[],\"ui_icons\":");
        assert!(project(vec![(id, raw.into_bytes())]).partial);
    }

    #[test]
    fn limits_and_conflicts() {
        for n in [127, 128, 129] {
            let mut rows = (0..n - 1).map(|i| row(i, 0)).collect::<Vec<_>>();
            rows.push(row(n, 1));
            let p = project(rows);
            assert_eq!(
                (p.items.len(), p.partial),
                if n > 128 { (0, true) } else { (1, false) }
            );
        }
        for n in [63, 64, 65] {
            let mut rows = (0..n).map(|i| row(i, 1)).collect::<Vec<_>>();
            rows.push(("bad".into(), b"{}".to_vec()));
            let p = project(rows);
            assert!(p.partial);
            assert_eq!(p.items.len(), if n > 64 { 0 } else { n });
        }
        for n in [255, 256, 257] {
            let mut rows = (0..16).map(|i| row(i, 15)).collect::<Vec<_>>();
            rows.push(row(16, (n - 240).min(16)));
            if n > 256 {
                rows.push(row(17, 1))
            }
            let p = project(rows);
            assert_eq!(p.items.len(), n.min(256));
            assert_eq!(p.partial, n > 256);
        }
        let p = resolve(vec![row(0, 2), row(1, 1)], &Default::default(), |_| {
            "a".repeat(24)
        });
        assert!(p.partial);
        assert_eq!(p.items.len(), 1);
        let theme = p.items.into_iter().map(|(key, v)| (key, v.icon)).collect();
        let p = resolve(vec![row(0, 2)], &theme, |_| "a".repeat(24));
        assert!(!p.partial);
        assert_eq!(p.items.len(), 1);
    }
}
