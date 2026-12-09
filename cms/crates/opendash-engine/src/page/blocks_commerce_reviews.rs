use std::fmt::Write as _;

use crate::storage::commerce::{PublicProductReviewView, PublicProductReviewsPage};

use super::blocks_layout_surface::{
    block_spacing_wrappers, normalized_block_props, wrap_margin_if_needed,
};
use super::escape_html;

fn render_star_text(rating: i64) -> String {
    let clamped = rating.clamp(0, 5) as usize;
    let mut s = String::with_capacity(15);
    for idx in 0..5 {
        s.push(if idx < clamped { '★' } else { '☆' });
    }
    s
}

pub fn render_product_reviews_node(
    state: &crate::storage::builder::BuilderRenderContext,
    node: &opendash_core::builder::BlockNode,
    current_entry_id: Option<(i64, bool)>,
    is_preview: bool,
    vi: bool,
) -> String {
    let props = normalized_block_props(state, node);
    let heading = props
        .get("heading")
        .or_else(|| props.get("title"))
        .and_then(serde_json::Value::as_str)
        .filter(|s| !s.trim().is_empty())
        .unwrap_or(if vi {
            "Đánh giá sản phẩm"
        } else {
            "Customer reviews"
        });
    let limit = props
        .get("limit")
        .and_then(serde_json::Value::as_i64)
        .unwrap_or(10)
        .clamp(1, 20);
    let show_form = props
        .get("show_form")
        .and_then(serde_json::Value::as_bool)
        .unwrap_or(true);
    let mode = props
        .get("source_mode")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("current");
    let target_pid = if mode == "specific" {
        props
            .get("product_id")
            .and_then(serde_json::Value::as_i64)
            .filter(|&id| id > 0)
            .or_else(|| current_entry_id.and_then(|(id, is_prod)| is_prod.then_some(id)))
    } else {
        current_entry_id.and_then(|(id, is_prod)| is_prod.then_some(id))
    };
    if let Some(pid) = target_pid
        && let Some(rp) = state.commerce.product_reviews.get(&pid)
    {
        let (pad_cls, pad_fb, mar_cls, mar_fb) =
            block_spacing_wrappers(state, &node.block_id, &props);
        let mut html = render_product_reviews_block_html(pid, rp, heading, limit, show_form, vi);
        if !pad_cls.is_empty() || pad_fb {
            let extra = if pad_cls.is_empty() {
                String::new()
            } else {
                format!(" {}", pad_cls.join(" "))
            };
            let pad_attr = if pad_fb {
                " data-od-spacing=\"padding\""
            } else {
                ""
            };
            html = format!(
                "<div class=\"{}\"{pad_attr}>{html}</div>",
                extra.trim()
            );
        }
        wrap_margin_if_needed(&mar_cls, mar_fb, html)
    } else if is_preview {
        format!(
            "<div class=\"od-product-reviews border border-dashed p-6 opacity-70\">{}</div>",
            if vi {
                "Xem trước đánh giá sản phẩm"
            } else {
                "Product Reviews Preview"
            }
        )
    } else {
        String::new()
    }
}

pub fn render_review_card_html(rv: &PublicProductReviewView, vi: bool) -> String {
    let stars = render_star_text(rv.rating);
    let verified_badge = if rv.verified_purchase {
        let lbl = if vi {
            "Đã mua hàng"
        } else {
            "Verified buyer"
        };
        format!(
            " <span class=\"text-xs font-medium px-2 py-0.5 rounded border border-od-border\">{lbl}</span>"
        )
    } else {
        String::new()
    };
    let date_str = rv.created_at.get(..10).unwrap_or(&rv.created_at);
    let title_html = if rv.title.trim().is_empty() {
        String::new()
    } else {
        format!(
            "<div class=\"font-medium mt-1\">{}</div>",
            escape_html(&rv.title)
        )
    };
    let reply_html = match rv.admin_reply.as_deref() {
        Some(reply) if !reply.trim().is_empty() => {
            let reply_lbl = if vi {
                "Phản hồi từ cửa hàng"
            } else {
                "Store reply"
            };
            format!(
                "<div class=\"mt-2 pl-3 border-l-2 border-od-border text-sm opacity-90\"><strong>{reply_lbl}:</strong> {}</div>",
                escape_html(reply)
            )
        }
        _ => String::new(),
    };
    let initial = rv
        .author_name
        .trim()
        .chars()
        .next()
        .unwrap_or('?')
        .to_uppercase();
    format!(
        "<article class=\"border border-od-border rounded-lg p-4 space-y-2\">\
            <div class=\"flex flex-wrap items-center justify-between gap-2 text-sm\">\
                <div class=\"flex items-center gap-2.5\">\
                    <span class=\"w-7 h-7 rounded-full bg-od-surface-alt border border-od-border inline-flex items-center justify-center text-xs font-semibold shrink-0\" aria-hidden=\"true\">{initial}</span>\
                    <span class=\"font-semibold text-amber-500\" aria-label=\"{}/5\">{stars}</span>\
                    <span class=\"font-medium\">{}</span>{verified_badge}\
                </div>\
                <time class=\"text-xs opacity-70\">{}</time>\
            </div>\
            {title_html}\
            <p class=\"text-sm whitespace-pre-line\">{}</p>\
            {reply_html}\
        </article>",
        rv.rating,
        escape_html(&rv.author_name),
        escape_html(date_str),
        escape_html(&rv.body),
    )
}

pub fn render_product_reviews_block_html(
    entry_id: i64,
    page: &PublicProductReviewsPage,
    heading: &str,
    limit: i64,
    show_form: bool,
    vi: bool,
) -> String {
    let (
        verified_lbl,
        reply_lbl,
        reviews_word,
        empty_lbl,
        more_lbl,
        write_heading,
        rating_lbl,
        name_lbl,
        email_lbl,
        title_lbl,
        body_lbl,
        submit_lbl,
        pending_msg,
        approved_msg,
        star_word,
    ) = if vi {
        (
            "Đã mua hàng",
            "Phản hồi từ cửa hàng",
            "đánh giá",
            "Chưa có đánh giá nào cho sản phẩm này.",
            "Xem thêm đánh giá",
            "Viết đánh giá của bạn",
            "Số sao",
            "Họ tên",
            "Email (được giữ kín)",
            "Tiêu đề (tùy chọn)",
            "Nhận xét",
            "Gửi đánh giá",
            "Cảm ơn bạn! Đánh giá đã được ghi nhận và đang chờ duyệt.",
            "Cảm ơn bạn! Đánh giá của bạn đã được đăng.",
            "sao",
        )
    } else {
        (
            "Verified buyer",
            "Store reply",
            "reviews",
            "No reviews yet for this product.",
            "Load more reviews",
            "Write a review",
            "Rating",
            "Your name",
            "Email (kept private)",
            "Title (optional)",
            "Review",
            "Submit review",
            "Thank you! Your review is awaiting moderation.",
            "Thank you! Your review has been published.",
            "stars",
        )
    };

    let mut bars_html = String::new();
    let total_reviews = page.summary.approved_count.max(1);
    for star in (1..=5).rev() {
        let cnt = page.summary.counts_by_star[(star - 1) as usize];
        let pct = ((cnt * 100) / total_reviews).clamp(0, 100);
        let _ = write!(
            bars_html,
            "<div class=\"flex items-center gap-2 text-xs\">\
                <span class=\"w-12 tabular-nums shrink-0\">{star} {star_word}</span>\
                <span class=\"w-24 h-2 rounded-full bg-od-surface-alt overflow-hidden border border-od-border\"><span class=\"block h-full bg-od-primary\" style=\"width:{pct}%\"></span></span>\
                <span class=\"w-6 text-right tabular-nums text-od-muted\">{cnt}</span>\
            </div>"
        );
    }

    let mut list_html = String::new();
    if page.items.is_empty() {
        let _ = write!(
            list_html,
            "<p class=\"text-sm opacity-75\" data-od-reviews-empty>{empty_lbl}</p>"
        );
    } else {
        for rv in &page.items {
            list_html.push_str(&render_review_card_html(rv, vi));
        }
    }

    let more_btn = if page.total > page.items.len() as i64 {
        format!(
            "<div><button type=\"button\" class=\"px-4 py-2 border border-od-border rounded text-sm font-medium\" data-od-reviews-more data-entry-id=\"{entry_id}\" data-limit=\"{limit}\" data-offset=\"{}\" data-total=\"{}\">{more_lbl}</button></div>",
            page.items.len(),
            page.total,
        )
    } else {
        String::new()
    };

    let form_html = if show_form {
        let mut star_btns = String::new();
        for s in 1..=5 {
            let pressed = if s == 5 { "true" } else { "false" };
            let _ = write!(
                star_btns,
                "<button type=\"button\" class=\"od-star-btn\" data-rating-val=\"{s}\" aria-label=\"{s} {star_word}\" aria-pressed=\"{pressed}\">★</button>"
            );
        }
        format!(
            "<form class=\"border border-od-border rounded-lg p-4 space-y-3\" data-od-review-form data-entry-id=\"{entry_id}\" data-pending-msg=\"{pending_msg}\" data-approved-msg=\"{approved_msg}\">\
                <h3 class=\"font-semibold text-base\">{write_heading}</h3>\
                <div class=\"grid grid-cols-1 md:grid-cols-2 gap-3\">\
                    <div class=\"block text-sm space-y-1\">\
                        <span>{rating_lbl}</span>\
                        <div class=\"od-star-picker flex items-center gap-1\" data-od-star-picker>{star_btns}</div>\
                        <select name=\"rating\" class=\"sr-only\" tabindex=\"-1\" aria-label=\"{rating_lbl}\">\
                            <option value=\"5\" selected>5 ★★★★★</option><option value=\"4\">4 ★★★★☆</option><option value=\"3\">3 ★★★☆☆</option><option value=\"2\">2 ★★☆☆☆</option><option value=\"1\">1 ★☆☆☆☆</option>\
                        </select>\
                    </div>\
                    <label class=\"block text-sm space-y-1\"><span>{name_lbl}</span><input type=\"text\" name=\"author_name\" required maxlength=\"80\" class=\"w-full px-3 py-2 border border-od-border rounded\"></label>\
                    <label class=\"block text-sm space-y-1\"><span>{email_lbl}</span><input type=\"email\" name=\"author_email\" class=\"w-full px-3 py-2 border border-od-border rounded\"></label>\
                    <label class=\"block text-sm space-y-1\"><span>{title_lbl}</span><input type=\"text\" name=\"title\" maxlength=\"120\" class=\"w-full px-3 py-2 border border-od-border rounded\"></label>\
                </div>\
                <label class=\"block text-sm space-y-1\"><span>{body_lbl}</span><textarea name=\"body\" rows=\"3\" required minlength=\"3\" maxlength=\"2000\" class=\"w-full px-3 py-2 border border-od-border rounded\"></textarea></label>\
                <div class=\"flex flex-wrap items-center gap-3\">\
                    <button type=\"submit\" class=\"px-4 py-2 rounded bg-od-primary text-od-primary-text text-sm font-medium\">{submit_lbl}</button>\
                    <div class=\"text-sm\" data-od-review-msg></div>\
                </div>\
            </form>"
        )
    } else {
        String::new()
    };

    format!(
        "<section id=\"od-reviews-section\" class=\"od-product-reviews mt-10 border-t border-od-border pt-8 space-y-6\" data-od-reviews data-entry-id=\"{entry_id}\" data-limit=\"{limit}\" data-verified-label=\"{verified_lbl}\" data-reply-label=\"{reply_lbl}\">\
            <div class=\"flex flex-wrap items-start justify-between gap-4\">\
                <div>\
                    <h2 class=\"text-2xl font-bold\">{}</h2>\
                    <div class=\"text-sm opacity-80 mt-1\"><span class=\"font-semibold\" data-od-reviews-avg>{:.1}</span> / 5 (<span data-od-reviews-count>{}</span> {reviews_word})</div>\
                </div>\
                <div class=\"space-y-1\">{bars_html}</div>\
            </div>\
            <div class=\"space-y-4\" data-od-reviews-list>{list_html}</div>\
            {more_btn}\
            {form_html}\
        </section>",
        escape_html(heading),
        page.summary.average_rating,
        page.summary.approved_count,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::commerce::ProductReviewSummary;

    #[test]
    fn bilingual_product_reviews_block_never_mixes_locale_or_leaks_email() {
        let page = PublicProductReviewsPage {
            items: vec![PublicProductReviewView {
                id: 1,
                entry_id: 9,
                rating: 5,
                author_name: "Minh <script>".to_owned(),
                title: "Tuyệt".to_owned(),
                body: "Chất lượng tốt & bền".to_owned(),
                verified_purchase: true,
                admin_reply: Some("Cảm ơn bạn".to_owned()),
                admin_replied_at: Some("2026-12-06T00:00:00Z".to_owned()),
                created_at: "2026-12-06T00:00:00Z".to_owned(),
            }],
            summary: ProductReviewSummary {
                approved_count: 1,
                average_rating: 5.0,
                counts_by_star: [0, 0, 0, 0, 1],
            },
            total: 1,
        };
        let en = render_product_reviews_block_html(9, &page, "Reviews", 10, true, false);
        assert!(
            en.contains("Verified buyer") && en.contains("Store reply") && !en.contains("<script>")
        );
        assert!(!en.contains("Đã mua hàng") && !en.contains("Phản hồi từ cửa hàng"));

        let vi = render_product_reviews_block_html(9, &page, "Đánh giá", 10, true, true);
        assert!(vi.contains("Đã mua hàng") && vi.contains("Phản hồi từ cửa hàng"));
        assert!(!vi.contains("Verified buyer") && !vi.contains("Store reply"));
    }
}
