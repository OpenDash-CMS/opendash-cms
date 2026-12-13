use super::*;
use sqlx::SqliteConnection;

/// Read only the supplied data. Never follow remote paths, activate, or seed.
pub(in crate::storage) async fn audit_input(
    db: &SqlitePool,
    conn: &mut SqliteConnection,
    root: &Path,
    bp: &SiteBlueprintV1,
    candidate: &builder_preflight::Candidate,
) -> Result<(), BlueprintApplyError> {
    bp.validate().map_err(BlueprintApplyError::Validation)?;
    let mode = BlueprintApplyMode::Upsert;
    let locale = preflight::prepare_blueprint_preflight_in_conn(conn, bp, mode).await?;
    let mut forms = forms::load_existing_form_ids_in_conn(conn).await?;
    for (idx, f) in bp.contact_forms.iter().enumerate() {
        forms.entry(f.slug.clone()).or_insert(idx as i64 + 1);
    }
    let media =
        media::preflight_and_ingest_media(db, root, bp, &BlueprintApplyOptions::default(), true)
            .await?;
    ordered_writes::preview(conn, bp, &locale, &media, &forms, Some(candidate)).await?;
    Ok(())
}
