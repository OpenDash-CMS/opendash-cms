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
mod extension_form_checks;
pub(crate) use extension_form_checks::*;
mod block_render;
pub use block_render::*;

mod component_display;
use component_display::*;
mod query_hooks;
pub use query_hooks::*;
