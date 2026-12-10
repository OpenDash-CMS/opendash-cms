//! Trusted MiniJinja environment and AST helper utilities for declarative `block.json` templates.
//! Uses `AutoEscape::Html` by default while exposing the full trusted filter set including `| safe`.

use super::*;

pub fn trusted_block_environment_core() -> Environment<'static> {
    super::trusted_env::trusted_environment_base(true)
}
