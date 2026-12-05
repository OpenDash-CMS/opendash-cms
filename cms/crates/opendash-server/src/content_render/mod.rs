mod fallback_document;
pub(crate) use fallback_document::*;
mod date_format;
mod document_compose;
mod document_integrations;
use document_integrations::*;
mod entry_author;
mod entry_body;
mod entry_view;
mod entry_view_helpers;
mod l10n;
mod navigation;
mod page_render;
mod richtext_plain;
mod search_view;
mod template_types;
mod term_view;
mod theme_context;

pub use date_format::*;
pub use document_compose::*;
pub use entry_author::*;
pub use entry_body::*;
pub use entry_view::*;
pub use l10n::*;
pub use navigation::*;
pub use page_render::*;
pub use richtext_plain::*;
pub use search_view::*;
pub use template_types::*;
pub use term_view::*;
pub use theme_context::*;

#[cfg(test)]
#[path = "tests/tests/mod.rs"]
mod tests;
