use std::collections::BTreeSet;
// Static inspection of one verified revision. No render, mutation or package installation.
use super::*;
use crate::storage::{
    blueprint::{self, BlueprintApplyError, builder_preflight},
    overrides,
    theme::audit_checks::Checks,
};
use opendash_core::{
    blueprint::SiteBlueprintV1,
    builder::{BuilderContextTarget, BuilderDocument},
};
use serde_json::{Value, json};
use sqlx::SqliteConnection;

const MAX_BYTES: usize = 32 * 1024 * 1024;
const MAX_DOCS: usize = 2000;
#[derive(Default)]
pub(super) struct Report {
    pub(super) inventory: super::audit_editability::Inventory,
    identity: Value,
    checks: BTreeMap<&'static str, Value>,
    findings: Vec<Value>,
    errors: usize,
    warnings: usize,
    docs: usize,
    bytes: usize,
    truncated: bool,
}
impl Report {
    fn new(rev: &ThemeRevisionRecord, active: bool, kind: &str) -> Self {
        let mut s = Self {
            identity: json!({"theme_id":rev.theme_id,"revision_id":rev.revision_id,"digest":rev.revision_digest,"kind":kind,"active":active}),
            ..Default::default()
        };
        for k in [
            "source",
            "overrides",
            "documents",
            "blueprint",
            "install",
            "reinstall",
            "browser",
        ] {
            s.checks.insert(
                k,
                json!({"status":"not_run","checked":0,"errors":0,"warnings":0}),
            );
        }
        s
    }
    pub(super) fn checked(&mut self, k: &'static str) {
        let v = self.checks.get_mut(k).unwrap();
        if v["status"] == "not_run" {
            v["status"] = "pass".into()
        }
        v["checked"] = (v["checked"].as_u64().unwrap() + 1).into();
    }
    fn start(&mut self, k: &'static str) {
        self.checks.get_mut(k).unwrap()["status"] = "pass".into();
    }
    fn budget(&mut self, k: &'static str, n: usize) -> bool {
        if self.inventory.expired() {
            return false;
        }
        if self.docs >= MAX_DOCS || n > MAX_BYTES.saturating_sub(self.bytes) {
            self.truncated = true;
            self.inventory.interrupted = true;
            self.issue(k, k, "", "audit.limit", "Static scan budget exceeded", true);
            return false;
        }
        self.bytes += n;
        self.docs += 1;
        self.checked(k);
        true
    }
    pub(super) fn issue(
        &mut self,
        k: &'static str,
        target: &str,
        path: &str,
        code: &str,
        msg: &str,
        warning: bool,
    ) {
        let v = self.checks.get_mut(k).unwrap();
        let (count, severity) = if warning {
            self.warnings += 1;
            if v["status"] != "fail" {
                v["status"] = "review".into()
            }
            ("warnings", "warning")
        } else {
            self.errors += 1;
            v["status"] = "fail".into();
            ("errors", "error")
        };
        v[count] = (v[count].as_u64().unwrap() + 1).into();
        if self.findings.len() >= 200 {
            self.truncated = true;
            return;
        }
        let path = if path.len() <= 1024
            && path
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || b"._-[]".contains(&c))
        {
            path
        } else {
            "document"
        };
        self.findings.push(json!({"severity":severity,"check":k,"target":target,"path":path,"code":code,"message":msg}));
    }
    fn finish(mut self) -> ApiResult<Value> {
        self.findings.sort_by_cached_key(|f| {
            ["target", "path", "code"].map(|k| f[k].as_str().unwrap_or("").to_owned())
        });
        self.truncated |= self.findings.len() < self.errors + self.warnings;
        let status = if self.errors > 0 {
            "fail"
        } else if self.truncated || self.warnings > 0 {
            "review"
        } else {
            "pass"
        };
        self.inventory.response(json!({"schema_version":1,"theme":self.identity,"status":status,"checks":self.checks,"truncated":self.truncated,
        "counts":{"errors":self.errors,"warnings":self.warnings,"documents":self.docs},"diagnostics":self.findings}))
    }
    fn blueprint_error(&mut self, err: BlueprintApplyError) -> ApiResult<()> {
        let msg = "Invalid Blueprint input or unresolved reference";
        match err {
            BlueprintApplyError::Builder(list, truncated) => {
                self.truncated |= truncated;
                for d in list {
                    self.issue("blueprint", "blueprint", &d.path, d.code, msg, false)
                }
            }
            BlueprintApplyError::Validation(list) => {
                for err in list {
                    self.issue(
                        "blueprint",
                        "blueprint",
                        &err.path,
                        "blueprint.invalid",
                        msg,
                        false,
                    )
                }
            }
            BlueprintApplyError::Internal(_) => {
                return Err(ApiError::internal("Blueprint inspection failed"));
            }
            _ => self.issue(
                "blueprint",
                "blueprint",
                "",
                "blueprint.conflict",
                msg,
                false,
            ),
        }
        Ok(())
    }
}

async fn select(
    conn: &mut SqliteConnection,
    slug: &str,
    wanted: Option<&str>,
) -> ApiResult<(ThemeRevisionRecord, bool)> {
    let active:Option<String>=sqlx::query_scalar("SELECT revision_id FROM runtime_theme_selection WHERE theme_id=? AND revision_id IS NOT NULL").bind(slug).fetch_optional(&mut *conn).await?;
    let rid = wanted.or(active.as_deref());
    let mut rows=sqlx::query_as::<_,RevisionRow>("SELECT revision_id,theme_id,version,revision_digest,source_format,manifest_json,file_digests_json,provenance_json,created_at FROM runtime_theme_revisions WHERE theme_id=? AND (? IS NULL OR revision_id=?) ORDER BY revision_id LIMIT 2")
        .bind(slug).bind(rid).bind(rid).fetch_all(&mut *conn).await?;
    if rows.len() > 1 {
        return Err(ApiError::conflict("Specify revision_id for this theme"));
    }
    let rev = row_to_revision(
        rows.pop()
            .ok_or_else(|| ApiError::not_found("Theme revision not found"))?,
    )?;
    let is_active = active.as_ref() == Some(&rev.revision_id);
    Ok((rev, is_active))
}

pub async fn audit_theme(
    db: &SqlitePool,
    root: &Path,
    slug: &str,
    wanted: Option<&str>,
    input: Option<&Value>,
    page_request: Option<&Value>,
) -> ApiResult<Value> {
    let page = page_request
        .map(super::audit_pages::Page::new)
        .transpose()?;
    let _gate = crate::package_fs::gate().read().await;
    let mut tx = db.begin().await?;
    let (rev, active) = select(&mut tx, slug, wanted).await?;
    let folder = parse_folder_provenance(&rev.provenance_json);
    let mut report = Report::new(
        &rev,
        active,
        if folder.is_some() { "folder" } else { "zip" },
    );
    report.inventory.page = page;
    if report.inventory.page.is_some() {
        let version =
            sqlx::query_scalar::<_, i64>("SELECT version FROM runtime_theme_selection WHERE id=1")
                .fetch_optional(&mut *tx)
                .await?;
        report.inventory.bind(&json!([version, input]).to_string());
    }
    report.start("source");
    if !crate::storage::media::valid_media_id(&rev.revision_digest) {
        return Err(ApiError::conflict("Invalid registered digest"));
    }
    let dir = resolve_revision_source(root, &rev.revision_digest, &rev.provenance_json);
    let files = if crate::secrets::ensure_no_reparse_or_symlink(&dir).is_err()
        || (folder.is_none()
            && crate::secrets::ensure_no_reparse_or_symlink(&root.join("revisions")).is_err())
    {
        None
    } else {
        crate::theme::load_theme_files_from_dir(&dir).ok()
    };
    let Some(mut files) = files else {
        report.issue(
            "source",
            "theme",
            "",
            "theme.unreadable",
            "Package files unavailable",
            false,
        );
        return report.finish();
    };
    if folder.is_none() {
        files.remove(COMPLETE_MARKER);
    }
    let (actual, hashes) = compute_canonical_file_map_digest(&files);
    if (rev.revision_id.starts_with("folder:") && hashes != rev.file_digests)
        || (!rev.revision_id.starts_with("folder:") && actual != rev.revision_digest)
    {
        return Err(ApiError::conflict(
            "Package bytes changed since registration",
        ));
    }
    report.bytes = files.values().map(Vec::len).sum();
    if report.bytes > MAX_BYTES {
        report.inventory.interrupted = true;
        report.truncated = true;
        report.issue(
            "source",
            "theme",
            "",
            "audit.limit",
            "Source exceeds audit budget",
            true,
        );
        return report.finish();
    }
    let Ok(pkg) = crate::theme::validate_theme_files_detailed(files) else {
        report.issue(
            "source",
            "theme",
            "",
            "theme.invalid_package",
            "Theme package failed validation",
            false,
        );
        return report.finish();
    };
    if pkg.manifest.theme_id != slug {
        return Err(ApiError::conflict("Package identity changed"));
    }
    let candidate = builder_preflight::package_candidate(&pkg, actual.clone())
        .map_err(|_| ApiError::conflict("Cannot construct theme catalog"))?;
    let catalog = builder_preflight::catalog(&mut tx, Some(&candidate))
        .await
        .map_err(|_| ApiError::conflict("Provider conflict"))?;
    let bundle = live_bundle_builder::build_live_bundle_from_files(
        pkg.files,
        folder.as_deref().unwrap_or(slug),
        slug,
        actual,
    )
    .map_err(|_| ApiError::conflict("Cannot inspect package"))?;
    let theme = active_theme_from_bundle(rev.clone(), &bundle);
    let checks = Checks {
        catalog: &catalog,
        theme: &theme,
        active,
    };
    let mut regions = BTreeSet::new();
    let sources = theme
        .templates
        .iter()
        .map(|(k, v)| (k.clone(), v))
        .chain(
            theme
                .page_layouts
                .iter()
                .map(|(k, v)| (format!("page_layout:{k}"), v)),
        )
        .chain(theme.parts.iter().map(|(k, v)| (format!("part:{k}"), v)));
    let mut sources: Vec<_> = sources.collect();
    if page_request.is_some() {
        sources.sort_by(|a, b| a.0.cmp(&b.0));
    }
    for (key, raw) in sources {
        if !report.budget("source", 0) {
            break;
        }
        if checks.source(&mut tx, &mut report, &key, raw).await? {
            regions.insert(key);
        }
    }
    report.start("overrides");
    let overrides=sqlx::query_as::<_,(i64,String,i64)>("SELECT id,canonical_target_key,length(cast(ast_json as blob)) FROM template_overrides WHERE base_theme_scope=? ORDER BY canonical_target_key,id LIMIT 2001").bind(slug).fetch_all(&mut *tx).await?;
    for (id, key, size) in overrides {
        if !report.budget("overrides", size as usize) {
            break;
        }
        let target = format!("override:{id}");
        report.inventory.begin("overrides", &target);
        // Part and layout keys have fast parsing paths. Check their identifier
        // syntax before copying a stored key into a client-visible report.
        let Some(t) = overrides::target_from_key(&key)
            .ok()
            .filter(|t| t.canonical_key().as_deref() == Ok(key.as_str()))
        else {
            report.issue(
                "overrides",
                &target,
                "",
                "override.invalid_target",
                "Unknown target",
                false,
            );
            continue;
        };
        report.inventory.describe("invalid", Some(&key), None, None);
        let is_core_page_layout = t.kind == opendash_core::theme::TemplateCandidateKind::PageLayout
            && t.layout_key
                .as_deref()
                .and_then(opendash_core::theme::find_core_page_layout)
                .is_some();
        if !regions.contains(&key) && !is_core_page_layout {
            report.issue(
                "overrides",
                &target,
                "",
                "override.stale",
                "Editable source region unavailable",
                false,
            );
        }
        let raw: String = sqlx::query_scalar("SELECT ast_json FROM template_overrides WHERE id=?")
            .bind(id)
            .fetch_one(&mut *tx)
            .await?;
        report.inventory.bind(&raw);
        let Ok(doc) = overrides::decode_layout_payload(&raw, overrides::layout_region(&t)) else {
            report.issue(
                "overrides",
                &target,
                "",
                "override.invalid",
                "Invalid override",
                false,
            );
            continue;
        };
        report
            .inventory
            .describe("override", Some(&key), overrides::layout_region(&t), None);
        let ctx = crate::theme::builder_context_for_manifest(&t, Some(&theme.manifest));
        checks
            .document(&mut tx, &mut report, "overrides", &target, &doc, &ctx)
            .await?;
    }
    if active {
        report.start("documents");
        // Patterns and pending Blueprint imports have stored ASTs. Startup
        // moves ordinary entries to marked-up bodies. Admit each entry once
        // and size the decoded input before fetching it into the process.
        let entries = sqlx::query_as::<_, (i64, String, bool, i64)>(
            "WITH docs AS (
                SELECT e.id, e.content_type_key, d.entry_id IS NULL AS from_body,
                    CASE WHEN d.entry_id IS NOT NULL THEN d.document_json
                         WHEN e.content_type_key != 'pattern' AND json_valid(e.values_json)
                         THEN json_extract(e.values_json,'$.body') END AS payload
                FROM content_entries e LEFT JOIN entry_builder_documents d ON d.entry_id=e.id
                WHERE e.trashed_at IS NULL
            )
            SELECT id, content_type_key, from_body, length(CAST(payload AS BLOB))
            FROM docs WHERE NOT from_body OR (typeof(payload)='text' AND instr(payload,'<!-- od:')>0)
            ORDER BY id LIMIT 2001",
        ).fetch_all(&mut *tx).await?;
        for (id, content_type, from_body, size) in entries {
            if !report.budget("documents", size as usize) {
                break;
            }
            let raw: String = if from_body {
                sqlx::query_scalar(
                    "SELECT json_extract(values_json,'$.body') FROM content_entries WHERE id=?",
                )
            } else {
                sqlx::query_scalar(
                    "SELECT document_json FROM entry_builder_documents WHERE entry_id=?",
                )
            }
            .bind(id)
            .fetch_one(&mut *tx)
            .await?;
            report.inventory.bind(&raw);
            let target = format!("entry:{id}");
            report.inventory.begin("documents", &target);
            let decoded = if from_body {
                let parsed = opendash_core::builder_blocks::parse_blocks_lenient_with_schemas(
                    &raw, &catalog,
                );
                (!parsed.had_recovery && parsed.diagnostics.is_empty()).then_some(parsed.document)
            } else {
                BuilderDocument::from_json(raw.as_bytes()).ok()
            };
            let Some(doc) = decoded else {
                report.issue(
                    "documents",
                    &target,
                    "",
                    "builder.invalid_body",
                    "Invalid Builder document",
                    false,
                );
                continue;
            };
            report.inventory.describe("entry", None, None, None);
            let ctx = if content_type == "pattern" {
                BuilderContextTarget::Pattern
            } else {
                BuilderContextTarget::EntryBody { content_type }
            };
            checks
                .document(&mut tx, &mut report, "documents", &target, &doc, &ctx)
                .await?;
        }
    }
    if let Some(input) = input
        && report.budget("blueprint", input.to_string().len())
    {
        let bp: SiteBlueprintV1 = serde_json::from_value(input.clone())
            .map_err(|_| ApiError::bad_request("Invalid Blueprint"))?;
        if bp.theme.as_ref().and_then(|t|t.activate.as_deref()).is_some_and(|s|!matches!(s.strip_prefix("folder:").unwrap_or(s),v if v==slug||Some(v)==folder.as_deref())){
            report.issue("blueprint","blueprint","theme.activate","blueprint.wrong_theme","Blueprint targets another theme",false);
        }else if let Err(e)=blueprint::audit_input(db,&mut tx,root,&bp,&candidate).await{
            report.blueprint_error(e)?;
        }
    }
    tx.rollback().await?;
    let mut verify = db.begin().await?;
    let (now, live) = select(&mut verify, slug, Some(&rev.revision_id)).await?;
    if now.revision_digest != rev.revision_digest || live != active {
        return Err(ApiError::conflict("Theme changed during audit"));
    }
    report.finish()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn omitted_error_still_fails() {
        let mut r = Report::default();
        r.checks.insert(
            "source",
            json!({"status":"pass","checked":0,"errors":0,"warnings":0}),
        );
        for _ in 0..200 {
            r.issue(
                "source",
                "index",
                "",
                "theme.dynamic_part",
                "Unknown call",
                true,
            )
        }
        r.issue("source", "index", "", "theme.invalid", "Invalid", false);
        let result = r.finish().unwrap();
        assert_eq!(result["status"], "fail");
        assert_eq!(result["truncated"], true);
        assert_eq!(result["counts"]["errors"], 1);
        assert_eq!(result["diagnostics"].as_array().unwrap().len(), 200);
    }
}
