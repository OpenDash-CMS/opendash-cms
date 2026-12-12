//! Static, route-specific BuilderDocument V1 contracts for storefront transactions.
use super::{BlockNode, BuilderDocument, MAX_BUILDER_DEPTH, MAX_BUILDER_NODES};
use std::collections::BTreeSet;

pub fn required(slug: &str) -> Option<&'static [&'static str]> {
    Some(match slug {
        "cart" => &["cart-items", "cart-coupon", "cart-summary"],
        "checkout" => &[
            "checkout-contact",
            "checkout-address",
            "shipping-methods",
            "payment-methods",
            "checkout-summary",
            "checkout-submit",
        ],
        "order-received" => &["order-confirmation"],
        "order-lookup" => &["order-tracking"],
        "account" => &["customer-account", "customer-addresses"],
        "account-orders" => &["customer-orders", "customer-downloads"],
        "download-claim" => &["customer-downloads"],
        _ => return None,
    })
}

pub fn parse(slug: &str, bytes: &[u8]) -> Result<BuilderDocument, String> {
    let required = required(slug).ok_or_else(|| format!("unsupported commerce route {slug}"))?;
    let doc = BuilderDocument::from_json(bytes).map_err(|e| e.to_string())?;
    let mut ids = BTreeSet::new();
    let mut remaining = required.iter().copied().collect::<BTreeSet<_>>();
    if slug == "checkout"
        && (doc.blocks.len() != 1 || doc.blocks[0].block_id != "core/checkout-form")
    {
        return Err("blocks: checkout requires a single checkout-form root".into());
    }
    visit(
        &doc.blocks,
        "blocks",
        1,
        &mut ids,
        &mut remaining,
        slug == "checkout",
    )?;
    if !remaining.is_empty() {
        return Err(format!("blocks: missing {remaining:?}"));
    }
    Ok(doc)
}

fn visit(
    nodes: &[BlockNode],
    path: &str,
    depth: usize,
    ids: &mut BTreeSet<String>,
    remaining: &mut BTreeSet<&str>,
    form: bool,
) -> Result<(), String> {
    for (idx, n) in nodes.iter().enumerate() {
        let at = format!("{path}[{idx}]");
        let err = |msg: &str| format!("{at} ({}): {msg}", n.id);
        if depth > MAX_BUILDER_DEPTH
            || ids.len() >= MAX_BUILDER_NODES
            || n.id.is_empty()
            || n.id.len() > 128
            || !n
                .id
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || b"_-".contains(&c))
            || !ids.insert(n.id.clone())
        {
            return Err(err("invalid ID, duplicate or tree limit"));
        }
        if !n.props.is_empty() || n.meta.is_some() {
            return Err(err("transaction nodes require static visible defaults"));
        }
        let key = n
            .block_id
            .strip_prefix("core/")
            .ok_or_else(|| err("expected core block"))?;
        if matches!(key, "row" | "column" | "stack") || (form && key == "checkout-form") {
            if n.children.is_empty() {
                return Err(err("empty container"));
            }
            visit(
                &n.children,
                &format!("{at}.children"),
                depth + 1,
                ids,
                remaining,
                false,
            )?;
        } else if !n.children.is_empty() || !remaining.remove(key) {
            return Err(err("unexpected or repeated route component"));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn transaction_shapes() {
        for slug in [
            "cart",
            "checkout",
            "order-received",
            "order-lookup",
            "account",
            "account-orders",
            "download-claim",
        ] {
            let mut leaves: Vec<_> = required(slug)
                .unwrap()
                .iter()
                .map(|k| json!({"id":k,"block_id":format!("core/{k}")}))
                .collect();
            leaves.reverse();
            let encode = |v: &Vec<serde_json::Value>| {
                let blocks = if slug == "checkout" {
                    json!([{"id":"root","block_id":"core/checkout-form","children":v}])
                } else {
                    json!(v)
                };
                json!({"schema_version":1,"blocks":blocks}).to_string()
            };
            assert!(parse(slug, encode(&leaves).as_bytes()).is_ok());
            leaves.push(leaves[0].clone());
            assert!(parse(slug, encode(&leaves).as_bytes()).is_err());
            leaves.pop();
            leaves[0]["meta"] = json!({"visibility":{"hide_mobile":true}});
            assert!(parse(slug, encode(&leaves).as_bytes()).is_err());
            leaves.pop();
            assert!(parse(slug, encode(&leaves).as_bytes()).is_err());
        }
    }
}
