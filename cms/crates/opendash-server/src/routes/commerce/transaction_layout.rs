//! Build source exclusively from embedded, trusted Commerce fragments.
use opendash_core::builder::{BlockNode, commerce_layout};

fn between<'a>(src: &'a str, from: &str, to: &str) -> Option<&'a str> {
    let (_, tail) = src.split_once(&format!("{{# od:{from} #}}"))?;
    Some(tail.split_once(&format!("{{# od:{to} #}}"))?.0)
}
fn section(slug: &str, src: &str, key: &str) -> Option<String> {
    let part = |a, b| between(src, a, b);
    Some(match (slug, key) {
        ("cart", "cart-items") => part(key, "cart-summary")?.to_string(),
        ("cart", "cart-summary") => {
            format!("{}{}", part(key, "cart-coupon")?, part("totals", "end")?)
        }
        ("cart", "cart-coupon") => part(key, "totals")?.to_string(),
        ("checkout", "checkout-contact") => part(key, "checkout-address")?.to_string(),
        ("checkout", "checkout-address") => format!(
            "{}{}",
            part(key, "shipping-methods")?,
            part("digital", "payment-methods")?
        ),
        ("checkout", "shipping-methods") => format!(
            "{{% if commerce.cart.requires_shipping %}}{}{{% endif %}}",
            part(key, "digital")?
        ),
        ("checkout", "payment-methods") => part(key, "close")?.to_string(),
        ("checkout", "checkout-summary") => format!("{}</aside>", part(key, "checkout-submit")?),
        ("checkout", "checkout-submit") => part(key, "aside")?.to_string(),
        ("order-received" | "order-lookup", _) => src.to_string(),
        ("account", "customer-account") => part(key, "customer-addresses")?.to_owned(),
        ("account", "customer-addresses") => part(key, "end")?.to_owned(),
        ("account-orders", "customer-orders") => format!(
            "{}{}",
            part(key, "customer-downloads")?,
            part("close", "end")?
        ),
        ("account-orders", "customer-downloads") => format!(
            "{{% if commerce.customer and commerce.selected_order %}}{}{{% endif %}}",
            part(key, "close")?
        ),
        ("download-claim", "customer-downloads") => src.to_owned(),
        _ => return None,
    })
}

fn children(slug: &str, src: &str, nodes: &[BlockNode]) -> Option<String> {
    let mut out = String::new();
    for node in nodes {
        let key = node.block_id.strip_prefix("core/")?;
        let html = if node.children.is_empty() {
            section(slug, src, key)?
        } else {
            children(slug, src, &node.children)?
        };
        let class = if key == "row" {
            "grid grid-cols-1 md:grid-cols-2 gap-4"
        } else {
            "space-y-4 min-w-0"
        };
        out.push_str(&format!(
            r#"<div data-od-component="{key}" class="{class}">{html}</div>"#
        ));
    }
    Some(out)
}

pub(super) fn compose(slug: &str, json: &str) -> Option<String> {
    let doc = commerce_layout::parse(slug, json.as_bytes()).ok()?;
    let src = crate::builtin_themes::commerce::builtin_commerce_template(slug)?;
    let body = children(slug, src, &doc.blocks)?;
    let first = match slug {
        "cart" => "cart-items",
        "checkout" => "grid",
        "account" => "customer-account",
        "account-orders" => "customer-orders",
        _ => return Some(body),
    };
    let before = src.split_once(&format!("{{# od:{first} #}}"))?.0;
    let after = src.split_once("{# od:end #}")?.1;
    Some(format!(
        r#"{before}<div class="lg:col-span-12 space-y-6">{body}</div>{after}"#
    ))
}

pub(super) fn insert(shell: String, slot: &str, fragment: &str) -> Option<String> {
    let (before, after) = shell.split_once(slot)?;
    let prefix = before.to_ascii_lowercase();
    let suffix = after.to_ascii_lowercase();
    if after.contains(slot)
        || !prefix.contains("<body")
        || !suffix.contains("</body>")
        || prefix.rfind('<') > prefix.rfind('>')
        || [
            "form", "script", "style", "template", "textarea", "title", "noscript",
        ]
        .iter()
        .any(|tag| prefix.rfind(&format!("<{tag}")) > prefix.rfind(&format!("</{tag}")))
        || shell.contains("data-od-checkout-form")
        || shell.contains("data-od-component=")
    {
        return None;
    }
    Some(format!("{before}{fragment}{after}"))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cannot_drop_repeat_or_nest() {
        for shell in [
            "<body></body>",
            "<body>xx</body>",
            "<body><form>x</form></body>",
            "<body><p title='x'></p></body>",
        ] {
            assert!(insert(shell.into(), "x", "<form></form>").is_none());
        }
        assert_eq!(
            insert("<body>x</body>".into(), "x", "ok").unwrap(),
            "<body>ok</body>"
        );
    }

    #[test]
    fn builtin_cart_checkout_and_account_compose_preserve_ux_markers() {
        let cart_json = r#"{"schema_version":1,"blocks":[
            {"id":"c1","block_id":"core/cart-items"},
            {"id":"c2","block_id":"core/cart-coupon"},
            {"id":"c3","block_id":"core/cart-summary"}
        ]}"#;
        let cart_html = compose("cart", cart_json).expect("cart compose");
        assert!(cart_html.contains("data-od-component=\"cart-coupon\""));
        assert!(cart_html.contains("for=\"od-cart-coupon-input\""));
        assert!(cart_html.contains("id=\"od-cart-coupon-input\""));
        assert!(cart_html.contains("data-cart-empty="));

        let checkout_json = r#"{"schema_version":1,"blocks":[
            {"id":"root","block_id":"core/checkout-form","children":[
                {"id":"b1","block_id":"core/checkout-contact"},
                {"id":"b2","block_id":"core/checkout-address"},
                {"id":"b3","block_id":"core/shipping-methods"},
                {"id":"b4","block_id":"core/payment-methods"},
                {"id":"b5","block_id":"core/checkout-summary"},
                {"id":"b6","block_id":"core/checkout-submit"}
            ]}
        ]}"#;
        let checkout_html = compose("checkout", checkout_json).expect("checkout compose");
        assert_eq!(checkout_html.matches("data-od-quote-retry").count(), 1);
        assert!(checkout_html.contains(r#"method="post" data-od-managed-form"#));
        assert!(checkout_html.contains("disabled data-od-await-js"));
        assert_eq!(checkout_html.matches("commerce.country_choices").count(), 2);

        let account_json = r#"{"schema_version":1,"blocks":[
            {"id":"a1","block_id":"core/customer-account"},
            {"id":"a2","block_id":"core/customer-addresses"}
        ]}"#;
        let account_html = compose("account", account_json).expect("account compose");
        assert!(account_html.contains("data-od-auth-shell"));
        assert!(account_html.contains("data-od-commerce-subnav"));
    }
}
