//! Template Engine MiniJinja 3.0.5 (Trusted & strict Untrusted), AST allowlist, and contextual HTML/URL/CSS validator.

use super::*;

pub(crate) use std::collections::{BTreeMap, BTreeSet};

pub(crate) use std::sync::{Arc, OnceLock, RwLock};

pub(crate) use argon2::password_hash::rand_core::{OsRng, RngCore};

pub(crate) use minijinja::{
    AutoEscape, Environment, UndefinedBehavior, Value,
    machinery::{
        ast::{Expr, Stmt},
        parse,
    },
    syntax::SyntaxConfig,
};

mod types;
pub use types::*;
mod composition_cache;
pub use composition_cache::*;
mod nonces;
pub use nonces::*;
mod preview;
pub use preview::*;
mod environment;
pub use environment::*;
mod trusted_env;
pub use trusted_env::*;
mod trusted_block_env;
pub use trusted_block_env::*;
mod trusted_loader;
pub use trusted_loader::*;
mod theme_form_checks;
pub use theme_form_checks::*;
mod theme_html_walker;
pub use theme_html_walker::*;
mod theme_url_scopes;
pub use theme_url_scopes::*;
mod theme_stmt_walker;
pub use theme_stmt_walker::*;
mod part_block_scopes;
use part_block_scopes::extend_part_block_scopes;
mod block_query_helpers;
pub(crate) use block_query_helpers::*;
mod block_filter_checks;
pub(crate) use block_filter_checks::*;
mod block_url_scopes;
pub use block_url_scopes::*;
mod block_stmt_walker;
pub use block_stmt_walker::*;
mod block_render;
pub use block_render::*;

mod component_display;
use component_display::*;
mod query_hooks;
pub use query_hooks::*;
