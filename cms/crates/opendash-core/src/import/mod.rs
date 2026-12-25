//! Pure domain contracts, WXR parser, slug normalizer, SEO extractor, and HTML transformer
//! for OpenDash's multi-source Data Import Pipeline (Wave 1: WordPress WXR).

pub mod seo_meta;
pub mod slug;
pub mod types;
pub mod wxr;
pub mod wxr_html;

pub use seo_meta::*;
pub use slug::*;
pub use types::*;
pub use wxr::*;
pub use wxr_html::*;
