use super::*;

pub(in crate::storage) type AttachedGroupRow = (
    String,
    String,
    Option<String>,
    String,
    String,
    String,
    String,
    String,
    String,
    i64,
    String,
    i32,
    i64,
    String,
    i64,
    String,
);

pub(in crate::storage) fn decode_attached_groups(
    group_rows: Vec<AttachedGroupRow>,
    domain: opendash_core::content::FieldGroupDomain,
) -> ApiResult<Vec<AttachedFieldGroupSnapshot>> {
    let mut snapshots = Vec::with_capacity(group_rows.len());
    for (
        group_id,
        g_owner_kind,
        g_owner_id,
        local_key,
        title,
        description,
        fields_json,
        loc_json,
        pres_json,
        active_int,
        def_region_str,
        def_order,
        collapsible_int,
        g_status_str,
        version,
        assoc_str,
    ) in group_rows
    {
        let fields: Vec<opendash_core::field_schema::FieldSpec> =
            serde_json::from_str(&fields_json).map_err(|_| {
                ApiError::internal("Dữ liệu fields_json của field group không hợp lệ.")
            })?;
        let location = parse_location_rules(&loc_json)?;
        let presentation =
            parse_presentation(&pres_json, &def_region_str, def_order, collapsible_int != 0)?;
        let status = FieldGroupStatus::from_db(&g_status_str)
            .ok_or_else(|| ApiError::internal("Trạng thái field group không hợp lệ."))?;
        snapshots.push(AttachedFieldGroupSnapshot {
            group_id,
            owner: parse_owner(&g_owner_kind, g_owner_id)?,
            local_key,
            title,
            description,
            domain,
            location,
            presentation,
            active: active_int != 0,
            fields,
            status,
            association_state: parse_declaration_state(&assoc_str)?,
            version,
        });
    }
    Ok(snapshots)
}
