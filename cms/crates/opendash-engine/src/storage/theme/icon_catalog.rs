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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::template_sec::{
        BlockRenderInputs, RenderBudget, RenderFormattingConfig, render_block_template_with_inputs,
    };
    use sqlx::Connection;
    use std::collections::BTreeMap;

    #[tokio::test]
    async fn plugin_icon_snapshot_one_read_for_one_hundred_blocks() {
        let mut conn = sqlx::SqliteConnection::connect("sqlite::memory:")
            .await
            .unwrap();
        let mut active = super::super::fallback::fallback_theme().unwrap();
        active.attach_icons(&mut conn).await.unwrap();
        assert!(active.icon_catalog.is_none());
        active.revision_id = "current:demo:1".into();
        sqlx::raw_sql("CREATE TABLE site_storage_layout(id INTEGER,format INTEGER);
            INSERT INTO site_storage_layout VALUES(1,2);
            CREATE TABLE installed_packages(kind TEXT,package_id TEXT,manifest_json TEXT,install_generation INTEGER,availability TEXT);
            CREATE TABLE plugins(id TEXT,enabled INTEGER,active_revision_id INTEGER);")
            .execute(&mut conn).await.unwrap();
        let rows = (0..16)
            .map(|i| {
                serde_json::json!({
                    "name":format!("box-{i}"),
                    "svg":r#"<svg viewBox="0 0 24 24"><path d="M1 2L3 4"/></svg>"#
                })
            })
            .collect::<Vec<_>>();
        for index in 0..16 {
            let owner = format!("provider-{index}");
            let manifest = serde_json::json!({"id":owner,"manifest_schema":4,"ui_icons":rows});
            sqlx::query("INSERT INTO installed_packages VALUES ('plugin',?,?,1,'ready')")
                .bind(&owner)
                .bind(manifest.to_string())
                .execute(&mut conn)
                .await
                .unwrap();
            sqlx::query("INSERT INTO plugins VALUES (?,1,1)")
                .bind(&owner)
                .execute(&mut conn)
                .await
                .unwrap();
        }
        conn.clear_cached_statements().await.unwrap();
        active.attach_icons(&mut conn).await.unwrap();
        assert_eq!(conn.cached_statements_size(), 1);
        assert_eq!(
            active.icon_catalog.as_ref().unwrap().plugins.items.len(),
            256
        );
        // A second provider read on this snapshot would now fail.
        sqlx::query("DROP TABLE installed_packages")
            .execute(&mut conn)
            .await
            .unwrap();
        let geometry = active.icon_geometry();
        let name = active
            .icon_catalog
            .as_ref()
            .unwrap()
            .plugins
            .items
            .keys()
            .next()
            .unwrap();
        let template = format!("<span>{{{{ od_icon('{name}') }}}}</span>");
        let mut budget = RenderBudget::new();
        budget.icon_nonces.set_shared_icons(geometry.clone());
        let empty = BTreeMap::new();
        let formatting = RenderFormattingConfig::default();
        for _ in 0..100 {
            let mut copy = active.clone();
            copy.attach_icons(&mut conn).await.unwrap();
            assert!(Arc::ptr_eq(&geometry, &copy.icon_geometry()));
            let html = render_block_template_with_inputs(
                "demo/box",
                &template,
                BlockRenderInputs {
                    hydrated_props: &empty,
                    local_richtext_nonces: None,
                    merged_options: None,
                    site_options: None,
                    menus: None,
                    children_html: None,
                    children_meta: None,
                    parent_ctx: None,
                    is_preview: false,
                    fmt_cfg: &formatting,
                    loop_context: None,
                    part_context: None,
                    query_bridge: None,
                },
                &mut budget,
            )
            .unwrap();
            assert!(html.len() > "<span></span>".len());
        }
        active.icon_catalog = None;
        assert!(active.attach_icons(&mut conn).await.is_err());
    }
}
