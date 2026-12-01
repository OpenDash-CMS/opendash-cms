//! Only verified selected sources may enter theme AST rendering. Diagnostic
//! loaders retain synthetic fallback metadata without changing the DB selection.
use super::*;

impl ActiveTheme {
    pub fn is_render_source(&self) -> bool {
        !self.revision_id.starts_with("fallback:")
    }
}

pub async fn load_render_theme(
    db: &SqlitePool,
    themes_root: &Path,
) -> ApiResult<Option<ActiveTheme>> {
    Ok(load_active_theme(db, themes_root)
        .await?
        .filter(ActiveTheme::is_render_source))
}

pub(in crate::storage) async fn load_render_theme_in_conn(
    conn: &mut sqlx::SqliteConnection,
    themes_root: &Path,
) -> ApiResult<Option<ActiveTheme>> {
    Ok(load_active_theme_in_conn(conn, themes_root)
        .await?
        .filter(ActiveTheme::is_render_source))
}
