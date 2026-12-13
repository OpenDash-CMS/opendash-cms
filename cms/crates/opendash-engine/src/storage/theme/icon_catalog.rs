//! Per-source snapshot. Keep the theme bundle and legacy picker arrays untouched.
use super::ActiveTheme;
use crate::{error::ApiResult, storage::plugin::icons};
use opendash_core::icons::{CORE_ICONS, metadata, plugin::Declarations};
use sha2::{Digest, Sha256};
use std::sync::{Arc, OnceLock};

#[derive(Debug)]
pub struct ResolvedIconCatalog {
    pub plugins: icons::Projection,
    pub digest: String,
    geometry: Arc<Declarations>,
}

fn core_digest() -> &'static [u8; 32] {
    static HASH: OnceLock<[u8; 32]> = OnceLock::new();
    HASH.get_or_init(|| {
        Sha256::digest(
            serde_json::to_vec(&(CORE_ICONS, metadata::bundled()))
                .expect("static core icon catalog"),
        )
        .into()
    })
}
impl ActiveTheme {
    pub async fn attach_icons_from_pool(&mut self, db: &sqlx::SqlitePool) -> ApiResult<()> {
        let mut conn = db.acquire().await?;
        self.attach_icons(&mut conn).await
    }
    pub(super) async fn attach_icons(
        &mut self,
        conn: &mut sqlx::SqliteConnection,
    ) -> ApiResult<()> {
        if self.icon_catalog.is_some() || !self.is_render_source() {
            return Ok(());
        }
        let plugins = icons::load(conn, &self.custom_icons).await?;
        let mut hash = Sha256::new();
        hash.update(core_digest());
        hash.update(serde_json::to_vec(&(
            &self.revision_digest,
            &self.custom_icons,
            &plugins,
        ))?);
        let mut geometry = self.custom_icons.clone();
        geometry.extend(
            plugins
                .items
                .iter()
                .map(|(key, item)| (key.clone(), item.icon.clone())),
        );
        for icon in geometry.values_mut() {
            icon.metadata = Default::default();
        }
        self.icon_catalog = Some(Arc::new(ResolvedIconCatalog {
            plugins,
            digest: format!("{:x}", hash.finalize()),
            geometry: Arc::new(geometry),
        }));
        Ok(())
    }
    pub(in crate::storage) fn icon_geometry(&self) -> Arc<Declarations> {
        self.icon_catalog
            .as_ref()
            .map(|c| c.geometry.clone())
            .unwrap_or_else(|| Arc::new(self.custom_icons.clone()))
    }
}
