use crate::content_render::PaginationView;
use opendash_core::field_schema::valid_safe_url;
use super::render::escape_html;

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn plain_pagination_preserves_localized_labels_and_safe_route_links() {
        let mut page = PaginationView::empty();
        page.next_url = Some("/en/posts?page=2".into());
        assert_eq!(render_plain_pagination(&page, true, "← Previous", "Next →"),
            "<span></span><ol></ol><a href=\"/en/posts?page=2\" rel=\"next\">Next →</a>");
        page.next_url = Some("javascript:alert(1)".into());
        assert!(!render_plain_pagination(&page, true, "<Prev>", "Next").contains("javascript:"));
    }
}

/// Unboxed link/list presentation of the same authorized pagination snapshot.
pub(super) fn render_plain_pagination(
    page: &PaginationView,
    numbers: bool,
    previous_label: &str,
    next_label: &str,
) -> String {
    let mut html = String::new();
    if let Some(url) = page.previous_url.as_deref().filter(|url| valid_safe_url(url)) {
        html.push_str(&format!("<a href=\"{}\" rel=\"prev\">{}</a>", escape_html(url), escape_html(previous_label)));
    } else if numbers {
        html.push_str("<span></span>");
    }
    if numbers {
        html.push_str("<ol>");
        for item in &page.pages {
            if item.is_ellipsis {
                html.push_str("<li><span aria-hidden=\"true\">…</span></li>");
            } else if let Some(number) = item.number {
                if item.is_current {
                    html.push_str(&format!("<li><span aria-current=\"page\">{number}</span></li>"));
                } else if let Some(url) = item.url.as_deref().filter(|url| valid_safe_url(url)) {
                    html.push_str(&format!("<li><a href=\"{}\">{number}</a></li>", escape_html(url)));
                }
            }
        }
        html.push_str("</ol>");
    }
    if let Some(url) = page.next_url.as_deref().filter(|url| valid_safe_url(url)) {
        html.push_str(&format!("<a href=\"{}\" rel=\"next\">{}</a>", escape_html(url), escape_html(next_label)));
    }
    html
}
