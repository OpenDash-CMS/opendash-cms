mod agent_ops;
pub mod commerce_layout;
mod document;
mod node_policy;
pub use node_policy::*;
mod template_edit_policy;
pub use template_edit_policy::*;
mod types;
mod validation;

pub use agent_ops::*;
pub use document::*;
pub use types::*;
pub use validation::*;

/// Maps deprecated legacy block IDs (`core/product-grid`) to their canonical replacement (`core/product-list`).
pub fn canonical_legacy_block_id(block_id: &str) -> &str {
    match block_id {
        "core/product-grid" => "core/product-list",
        other => other,
    }
}

#[cfg(test)]
#[path = "tests/tests/mod.rs"]
mod tests;
