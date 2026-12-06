use crate::{error::ApiResult, seo::SeoMetadataInput};
use opendash_core::{
    content::PatchField,
    revisions::CanonicalRevisionSeo,
    seo::{SeoAuthoring, SeoAuthoringPatch},
};

pub(super) fn merge_autosave_seo(
    saved: Option<&CanonicalRevisionSeo>,
    existing: Option<(bool, Option<&CanonicalRevisionSeo>)>,
    metadata: &PatchField<SeoMetadataInput>,
    authoring: &PatchField<SeoAuthoringPatch>,
) -> ApiResult<(bool, Option<CanonicalRevisionSeo>)> {
    let prior = match existing {
        Some((true, seo)) => seo,
        _ => saved,
    };
    let mut next = prior.cloned().unwrap_or_default();
    match metadata {
        PatchField::Omitted => {}
        PatchField::Clear => {
            next.title = None;
            next.description = None;
            next.og_image_id = None;
            next.canonical_url = None;
            next.noindex = false;
        }
        PatchField::Set(value) => {
            let clean = crate::seo::validate_seo_input(value)?;
            next.title = clean.title;
            next.description = clean.description;
            next.og_image_id = clean.og_image_id;
            next.canonical_url = clean.canonical_url;
            next.noindex = clean.noindex;
        }
    }
    let value = crate::storage::seo::merge_authoring(
        SeoAuthoring {
            robots: next.robots,
            focus_keywords: next.focus_keywords,
        },
        authoring,
    )?;
    next.robots = value.robots;
    next.focus_keywords = value.focus_keywords;
    let touched =
        !metadata.is_omitted() || !authoring.is_omitted() || existing.is_some_and(|(t, _)| t);
    Ok((touched, next.into_normalized()))
}
