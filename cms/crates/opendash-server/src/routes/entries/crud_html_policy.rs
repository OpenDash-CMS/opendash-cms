use std::collections::BTreeMap;

use opendash_core::content::{ContentEntryInput, EffectiveContentSchema, LocationEvalContext};
use serde_json::Value;

use crate::auth::SessionContext;

use super::*;

pub(super) async fn normalize_and_validate_entry_input(
    state: &crate::app::AppState,
    actor: &SessionContext,
    eff: &EffectiveContentSchema,
    loc_ctx: &LocationEvalContext,
    input: &mut ContentEntryInput,
    previous_values: Option<&BTreeMap<String, Value>>,
    unprocessable: bool,
) -> ApiResult<()> {
    let allow = entry_storage::resolve_caller_unfiltered_html(
        &state.db,
        &state.runtime_config.portable,
        state.recovery.is_safe_mode(),
        actor.user.role,
    )
    .await;
    let catalog = if allow {
        None
    } else {
        let mut conn = state.db.acquire().await?;
        Some(crate::storage::page::load_unified_block_catalog_in_conn(&mut conn).await?)
    };
    entry_storage::sanitize_disallowed_entry_values(
        eff,
        &mut input.values,
        previous_values,
        allow,
        catalog.as_ref(),
    )?;
    input
        .validate_against_effective_with_html_policy(eff, loc_ctx, previous_values, allow)
        .map_err(if unprocessable {
            ApiError::unprocessable
        } else {
            ApiError::bad_request
        })
}
