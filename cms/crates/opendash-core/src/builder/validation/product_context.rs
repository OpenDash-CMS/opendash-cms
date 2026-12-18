use super::{BlockNode, BuilderError};

pub(super) fn check(
    nodes: &[BlockNode],
    inside: bool,
    counts: &mut [usize; 2],
) -> Result<(), BuilderError> {
    walk(nodes, inside, counts, "blocks")
}
fn walk(
    nodes: &[BlockNode],
    inside: bool,
    counts: &mut [usize; 2],
    path: &str,
) -> Result<(), BuilderError> {
    for (index, node) in nodes.iter().enumerate() {
        let at = format!("{path}[{index}]");
        let invalid = |msg: &str| {
            BuilderError::Json(serde::de::Error::custom(format!(
                "{at} ({}): {msg}",
                node.id
            )))
        };
        if node.block_id == "core/commerce-condition" {
            fn forbidden(nodes: &[BlockNode]) -> bool {
                nodes.iter().any(|n| {
                    matches!(
                        n.block_id.as_str(),
                        "core/product-variants"
                            | "core/product-quantity"
                            | "core/product-add-to-cart"
                    ) || forbidden(&n.children)
                })
            }
            let pred = node
                .props
                .get("predicate")
                .map_or(Some("in_stock"), |v| v.as_str());
            if !(matches!(
                (inside, pred),
                (true, Some("in_stock" | "on_sale")) | (false, Some("logged_in"))
            )) || node.props.get("negate").is_some_and(|v| !v.is_boolean())
                || forbidden(&node.children)
            {
                return Err(invalid("Invalid condition context or conditional control"));
            }
            walk(&node.children, inside, counts, &format!("{at}.children"))?;
            continue;
        }
        if node.block_id == "core/product-field" {
            let source = node
                .props
                .get("source")
                .map_or(Some("title"), |v| v.as_str());
            if !inside
                || !node.children.is_empty()
                || !matches!(
                    source,
                    Some("title" | "image" | "url" | "price" | "stock" | "attribute")
                )
                || node
                    .props
                    .get("fallback")
                    .is_some_and(|v| v.as_str().is_none_or(|t| t.chars().count() > 200))
            {
                return Err(invalid("Invalid product field or missing product-card"));
            }
            if source == Some("attribute")
                && !node
                    .props
                    .get("attribute")
                    .and_then(|v| v.as_str())
                    .is_some_and(|key| {
                        !key.is_empty()
                            && key.len() <= 64
                            && key.bytes().all(|b| {
                                b.is_ascii_lowercase()
                                    || b.is_ascii_digit()
                                    || b == b'_'
                                    || b == b'-'
                            })
                    })
            {
                return Err(invalid("Invalid public attribute code"));
            }
            continue;
        }
        let key = node.block_id.as_str();
        if matches!(key, "core/product-list" | "core/related-products")
            && (node.children.len() > 1
                || node
                    .children
                    .iter()
                    .any(|child| child.block_id != "core/product-card"))
        {
            return Err(BuilderError::Invalid(
                "Product lists accept a single product-card template",
            ));
        }
        if key == "core/product-card" {
            if inside {
                return Err(BuilderError::Invalid("Nested product-card"));
            }
            walk(&node.children, true, &mut [0; 2], &format!("{at}.children"))?;
            continue;
        }
        let leaf = matches!(
            key,
            "core/product-price"
                | "core/product-stock"
                | "core/product-rating"
                | "core/product-attributes"
                | "core/product-quantity"
                | "core/product-variants"
                | "core/product-add-to-cart"
        );
        if leaf && !inside {
            return Err(BuilderError::Invalid(
                "Product component requires a product-card ancestor",
            ));
        }
        if inside
            && !leaf
            && !matches!(
                key,
                "core/stack"
                    | "core/row"
                    | "core/column"
                    | "core/badge"
                    | "core/entry-title"
                    | "core/entry-featured-image"
                    | "core/product-gallery"
                    | "core/heading"
                    | "core/text"
                    | "core/divider"
                    | "core/spacer"
                    | "core/icon"
            )
        {
            return Err(BuilderError::Invalid("Unsupported product-card child"));
        }
        if matches!(key, "core/product-variants" | "core/product-quantity") {
            let i = usize::from(key == "core/product-quantity");
            counts[i] += 1;
            if counts[i] > 1 {
                return Err(BuilderError::Invalid("Duplicate product control"));
            }
        }
        walk(&node.children, inside, counts, &format!("{at}.children"))?;
    }
    Ok(())
}
