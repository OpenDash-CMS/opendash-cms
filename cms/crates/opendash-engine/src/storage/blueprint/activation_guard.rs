use super::*;
use crate::storage::theme;
use sqlx::SqliteConnection;

#[derive(Debug, PartialEq, serde::Serialize)]
pub(super) struct Snapshot {
    version: i64,
    revision: Option<String>,
    theme: Option<String>,
    digest: Option<String>,
    files: BTreeMap<String, String>,
    plugins: Vec<(String, String, String)>,
}
fn conflict() -> BlueprintApplyError {
    BlueprintApplyError::Conflict("Theme or block providers changed during import".into())
}
fn recovery() -> BlueprintApplyError {
    BlueprintApplyError::Internal(
        "Blueprint activation recovery required. Verify theme selection and media references."
            .into(),
    )
}
impl Snapshot {
    pub async fn read(conn: &mut SqliteConnection) -> Result<Self, BlueprintApplyError> {
        let (version,revision,theme,digest,files)=sqlx::query_as::<_,(i64,Option<String>,Option<String>,Option<String>,String)>("SELECT a.version,a.revision_id,r.theme_id,r.revision_digest,coalesce(r.file_digests_json,'{}') FROM runtime_theme_selection a LEFT JOIN runtime_theme_revisions r ON r.revision_id=a.revision_id WHERE a.id=1")
            .fetch_optional(&mut *conn).await?.unwrap_or((1,None,None,None,"{}".into()));
        let plugins=sqlx::query_as("SELECT block_id,provider_status || ':' || declaration_state,revision_digest FROM builder_block_definitions WHERE owner_kind='plugin' ORDER BY block_id").fetch_all(&mut *conn).await?;
        Ok(Self {
            version,
            revision,
            theme,
            digest,
            files: serde_json::from_str(&files).map_err(|_| recovery())?,
            plugins,
        })
    }
    pub async fn verify(&self, conn: &mut SqliteConnection) -> Result<(), BlueprintApplyError> {
        if self != &Self::read(conn).await? {
            return Err(conflict());
        }
        Ok(())
    }
    pub async fn activate(
        &self,
        db: &SqlitePool,
        root: &Path,
        slug: &str,
        candidate: &builder_preflight::Candidate,
    ) -> Result<Self, BlueprintApplyError> {
        self.verify(&mut *db.acquire().await?).await?;
        let outcome = theme::activate_verified_folder(
            db,
            root,
            slug,
            Some(self.version),
            Some(&candidate.digest),
        )
        .await;
        let current = Self::read(&mut *db.acquire().await?).await?;
        let result = match outcome {
            Ok(RevisionActivationOutcome::Activated(v)) => v,
            _ if current.version == self.version && current != *self => return Err(recovery()),
            Ok(
                RevisionActivationOutcome::Stale
                | RevisionActivationOutcome::MissingExpectedVersion,
            ) => return Err(conflict()),
            _ => {
                return Err(BlueprintApplyError::Validation(vec![BlueprintFieldError {
                    path: "theme.activate".into(),
                    message: "Theme was not activated".into(),
                }]));
            }
        };
        if result.version != self.version + 1
            || current.version != result.version
            || current.revision != result.revision_id
        {
            return Err(conflict());
        }
        if current.theme.as_ref() != Some(&candidate.id)
            || (current
                .revision
                .as_deref()
                .is_some_and(|id| id.starts_with("current:"))
                && current.digest.as_ref() != Some(&candidate.digest))
            || current.plugins != self.plugins
        {
            self.restore(db, root, &current).await?;
            return Err(conflict());
        }
        Ok(current)
    }
    pub async fn restore(
        &self,
        db: &SqlitePool,
        root: &Path,
        activated: &Self,
    ) -> Result<(), BlueprintApplyError> {
        let result = self.restore_verified(db, root, activated).await;
        if result.is_err() {
            // Never revoke a newer selection or another writer's successful recovery.
            let mut tx = db.begin_with("BEGIN IMMEDIATE").await?;
            if &Self::read(&mut tx).await? == activated {
                sqlx::query("DELETE FROM theme_media_generation WHERE id=1")
                    .execute(&mut *tx)
                    .await?;
                tx.commit().await?;
                crate::cache::SiteCacheEpoch::global().bump();
                eprintln!(
                    "Blueprint recovery required for selection version {}",
                    activated.version
                );
                return Err(recovery());
            }
        }
        result
    }
    async fn restore_verified(
        &self,
        db: &SqlitePool,
        root: &Path,
        activated: &Self,
    ) -> Result<(), BlueprintApplyError> {
        activated.verify(&mut *db.acquire().await?).await?;
        if let Some(prev) = self.revision.as_deref() {
            let revision:Option<String>=sqlx::query_scalar("SELECT revision_id FROM runtime_theme_revisions WHERE theme_id=? AND revision_digest=? AND (revision_id=? OR (SELECT format FROM site_storage_layout WHERE id=1)=2) LIMIT 1")
                .bind(&self.theme).bind(&self.digest).bind(prev).fetch_optional(db).await?;
            let Some(revision) = revision else {
                return Err(recovery());
            };
            match theme::activate_verified_revision(
                db,
                root,
                &revision,
                Some(activated.version),
                Some(&self.files),
            )
            .await
            {
                Ok(RevisionActivationOutcome::Activated(_)) => {}
                Ok(RevisionActivationOutcome::Stale) => return Err(conflict()),
                _ => return Err(recovery()),
            }
            let after = Self::read(&mut *db.acquire().await?).await?;
            if after.version != activated.version + 1 {
                return Err(conflict());
            }
            if after.theme != self.theme || after.digest != self.digest || after.files != self.files
            {
                return Err(recovery());
            }
        } else {
            let mut tx = db.begin_with("BEGIN IMMEDIATE").await?;
            activated.verify(&mut tx).await?;
            let updated=sqlx::query("UPDATE theme_active_selection SET theme_id=NULL,revision_id=NULL,version=version+1 WHERE id=1 AND version=?")
                .bind(activated.version).execute(&mut *tx).await?;
            if updated.rows_affected() != 1 {
                return Err(conflict());
            }
            crate::storage::admin_extensions::set_theme_active_in_conn(&mut tx, None)
                .await
                .map_err(|_| recovery())?;
            Box::pin(theme::source_media::clear(&mut tx))
                .await
                .map_err(|_| recovery())?;
            tx.commit().await?;
            theme::live_cache::invalidate_live_theme_cache(Some(root), None);
            crate::page::BlockTemplateCache::global().clear();
            crate::template_sec::ThemeCompositionCache::global().clear();
            crate::cache::SiteCacheEpoch::global().bump();
        }
        Ok(())
    }
}
