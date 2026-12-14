//! Keep the taxonomy and effective locale in every lookup, including after a locale switch.
use super::{
    preflight::{PreflightLocalePlan, db_lookup_locale},
    references::invalid,
    *,
};
use sqlx::SqliteConnection;
use std::collections::BTreeSet;

pub(super) async fn lookup(
    conn: &mut SqliteConnection,
    kind: &str,
    locale: &str,
    slug: &str,
) -> Result<Option<i64>, BlueprintApplyError> {
    Ok(
        sqlx::query_scalar("SELECT id FROM taxonomy_terms WHERE kind=? AND locale=? AND slug=?")
            .bind(kind)
            .bind(locale)
            .bind(slug)
            .fetch_optional(conn)
            .await?,
    )
}

pub(super) async fn check(
    conn: &mut SqliteConnection,
    bp: &SiteBlueprintV1,
    plan: &PreflightLocalePlan,
    package: bool,
) -> Result<(), BlueprintApplyError> {
    let default = &plan.effective_default_locale;
    let implicit = references::implicit(bp, default);
    let mut known = implicit.clone();
    known.extend(bp.terms.iter().map(|t| {
        (
            t.taxonomy.clone(),
            t.locale.as_ref().unwrap_or(default).clone(),
            t.slug.clone(),
        )
    }));
    let mut checked = BTreeSet::new();
    if package {
        for (kind, _, _) in &implicit {
            eligibility(conn, &mut checked, "product", kind, "commerce.products").await?;
        }
    }
    for (i, e) in bp.entries.iter().enumerate() {
        let locale = e.locale.as_ref().unwrap_or(default);
        for (j, t) in e.terms.iter().enumerate() {
            let path = format!("entries[{i}].terms[{j}]");
            if package {
                eligibility(conn, &mut checked, &e.content_type, &t.taxonomy, &path).await?;
            }
            if known.insert((t.taxonomy.clone(), locale.clone(), t.slug.clone()))
                && (package
                    || lookup(conn, &t.taxonomy, db_lookup_locale(plan, locale), &t.slug)
                        .await?
                        .is_none())
            {
                return Err(invalid(&path, "Term is absent"));
            }
        }
    }
    Ok(())
}
async fn eligibility(
    conn: &mut SqliteConnection,
    checked: &mut BTreeSet<(String, String)>,
    ty: &str,
    kind: &str,
    path: &str,
) -> Result<(), BlueprintApplyError> {
    if checked.insert((ty.into(),kind.into())) && !sqlx::query_scalar::<_,bool>(
        "SELECT EXISTS(SELECT 1 FROM content_type_taxonomy_eligibility e JOIN taxonomy_definitions d ON d.key=e.taxonomy_kind
        WHERE e.content_type_key=? AND e.taxonomy_kind=? AND e.provider_status='active' AND e.declaration_state='declared'
        AND d.provider_status='active' AND d.declaration_state='declared')"
    ).bind(ty).bind(kind).fetch_one(conn).await? {
        return Err(invalid(path,"Taxonomy is not active for this content type"));
    }
    Ok(())
}
