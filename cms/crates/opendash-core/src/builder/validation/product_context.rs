use super::{BlockNode, BuilderError};

pub(super) fn check(
    nodes: &[BlockNode],
    inside: bool,
    counts: &mut [usize; 2],
) -> Result<(), BuilderError> {
    for node in nodes {
        let key = node.block_id.as_str();
        if matches!(
            key,
            "core/product-list" | "core/product-grid" | "core/related-products"
        ) && (node.children.len() > 1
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
            check(&node.children, true, &mut [0; 2])?;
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
        check(&node.children, inside, counts)?;
    }
    Ok(())
}
