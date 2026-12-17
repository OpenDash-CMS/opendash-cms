use serde::Serialize;

use super::PublicTermView;

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct BreadcrumbItem {
    pub name: String,
    pub url: Option<String>,
    pub is_current: bool,
}

pub fn home_breadcrumbs(home_label: &str, home_url: Option<&str>) -> Vec<BreadcrumbItem> {
    vec![BreadcrumbItem {
        name: home_label.to_owned(),
        url: home_url.map(str::to_owned),
        is_current: true,
    }]
}

pub fn archive_breadcrumbs(
    home_label: &str,
    home_url: Option<&str>,
    content_type_label: &str,
    archive_url: Option<String>,
) -> Vec<BreadcrumbItem> {
    vec![
        BreadcrumbItem {
            name: home_label.to_owned(),
            url: home_url.map(str::to_owned),
            is_current: false,
        },
        BreadcrumbItem {
            name: content_type_label.to_owned(),
            url: archive_url,
            is_current: true,
        },
    ]
}

pub fn taxonomy_breadcrumbs(
    home_label: &str,
    home_url: Option<&str>,
    mut ancestors: Vec<BreadcrumbItem>,
    term_name: &str,
    term_url: Option<String>,
) -> Vec<BreadcrumbItem> {
    let mut out = Vec::with_capacity(2 + ancestors.len());
    out.push(BreadcrumbItem {
        name: home_label.to_owned(),
        url: home_url.map(str::to_owned),
        is_current: false,
    });
    for item in &mut ancestors {
        item.is_current = false;
    }
    out.extend(ancestors);
    out.push(BreadcrumbItem {
        name: term_name.to_owned(),
        url: term_url,
        is_current: true,
    });
    out
}

#[allow(clippy::too_many_arguments)]
pub fn single_breadcrumbs(
    home_label: &str,
    home_url: Option<&str>,
    type_key: &str,
    content_type_label: &str,
    has_archive: bool,
    archive_url: Option<String>,
    primary_category: Option<&PublicTermView>,
    entry_title: &str,
    entry_url: Option<String>,
) -> Vec<BreadcrumbItem> {
    let mut out = vec![BreadcrumbItem {
        name: home_label.to_owned(),
        url: home_url.map(str::to_owned),
        is_current: false,
    }];
    if type_key != "page" && has_archive {
        out.push(BreadcrumbItem {
            name: content_type_label.to_owned(),
            url: archive_url,
            is_current: false,
        });
    }
    if let Some(cat) = primary_category {
        out.push(BreadcrumbItem {
            name: cat.name.clone(),
            url: cat.url.clone(),
            is_current: false,
        });
    }
    out.push(BreadcrumbItem {
        name: entry_title.to_owned(),
        url: entry_url,
        is_current: true,
    });
    out
}

pub fn not_found_breadcrumbs(
    home_label: &str,
    home_url: Option<&str>,
    not_found_label: &str,
) -> Vec<BreadcrumbItem> {
    vec![
        BreadcrumbItem {
            name: home_label.to_owned(),
            url: home_url.map(str::to_owned),
            is_current: false,
        },
        BreadcrumbItem {
            name: not_found_label.to_owned(),
            url: None,
            is_current: true,
        },
    ]
}

pub fn search_breadcrumbs(
    home_label: &str,
    home_url: Option<&str>,
    search_label: &str,
) -> Vec<BreadcrumbItem> {
    not_found_breadcrumbs(home_label, home_url, search_label)
}

/// Builds a Schema.org `BreadcrumbList` JSON-LD block from resolved breadcrumbs.
pub fn build_breadcrumb_json_ld(
    breadcrumbs: &[BreadcrumbItem],
    origin: &str,
) -> Option<serde_json::Value> {
    if breadcrumbs.is_empty() {
        return None;
    }
    let clean_origin = origin.trim().trim_end_matches('/');
    let items: Vec<serde_json::Value> = breadcrumbs
        .iter()
        .enumerate()
        .map(|(idx, item)| {
            let mut obj = serde_json::Map::new();
            obj.insert(
                "@type".to_owned(),
                serde_json::Value::String("ListItem".to_owned()),
            );
            obj.insert("position".to_owned(), serde_json::json!(idx + 1));
            obj.insert(
                "name".to_owned(),
                serde_json::Value::String(item.name.clone()),
            );
            if let Some(raw_url) = item.url.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
                let resolved = if raw_url.starts_with("https://") || raw_url.starts_with("http://")
                {
                    raw_url.to_owned()
                } else if !clean_origin.is_empty() {
                    if raw_url == "/" {
                        format!("{clean_origin}/")
                    } else if raw_url.starts_with('/') {
                        format!("{clean_origin}{raw_url}")
                    } else {
                        format!("{clean_origin}/{raw_url}")
                    }
                } else {
                    raw_url.to_owned()
                };
                obj.insert("item".to_owned(), serde_json::Value::String(resolved));
            }
            serde_json::Value::Object(obj)
        })
        .collect();
    Some(serde_json::json!({
        "@context": "https://schema.org",
        "@type": "BreadcrumbList",
        "itemListElement": items,
    }))
}

#[cfg(test)]
mod tests {
    use super::{BreadcrumbItem, build_breadcrumb_json_ld};

    #[test]
    fn breadcrumb_json_ld_handles_empty_relative_and_missing_urls() {
        assert!(build_breadcrumb_json_ld(&[], "https://shop.example").is_none());

        let items = vec![
            BreadcrumbItem {
                name: "Trang chủ".to_owned(),
                url: Some("/".to_owned()),
                is_current: false,
            },
            BreadcrumbItem {
                name: "Tài khoản".to_owned(),
                url: Some("/account".to_owned()),
                is_current: false,
            },
            BreadcrumbItem {
                name: "Đơn hàng của tôi".to_owned(),
                url: None,
                is_current: true,
            },
        ];
        let ld = build_breadcrumb_json_ld(&items, "https://shop.example/").unwrap();
        assert_eq!(ld["@context"], "https://schema.org");
        assert_eq!(ld["@type"], "BreadcrumbList");
        let list = ld["itemListElement"].as_array().unwrap();
        assert_eq!(list.len(), 3);
        assert_eq!(list[0]["position"], 1);
        assert_eq!(list[0]["item"], "https://shop.example/");
        assert_eq!(list[1]["item"], "https://shop.example/account");
        assert!(list[2].get("item").is_none());
    }
}
