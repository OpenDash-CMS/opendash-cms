use super::*;

#[allow(clippy::too_many_arguments)]
pub(crate) fn validate_context_capabilities<'a>(
    spec: &'a FieldSpec,
    ctx: FieldContext,
    in_group: bool,
    in_repeater: bool,
    seen_css_vars: &mut BTreeSet<&'a str>,
) -> Result<(), &'static str> {
    let ft = spec.field_type;

    if spec.acl.is_some()
        && !matches!(
            ctx,
            FieldContext::Content | FieldContext::Term | FieldContext::Options
        )
    {
        return Err("acl is only valid on Content, Term and Options.");
    }
    if spec.declaration_state.is_some()
        && !matches!(
            ctx,
            FieldContext::Content | FieldContext::Term | FieldContext::Options
        )
    {
        return Err("declaration_state is only valid on Content, Term and Options.");
    }
    if ctx == FieldContext::Options
        && !in_group
        && !in_repeater
        && let Some(acl) = &spec.acl
    {
        let min_view = acl.min_view_role.unwrap_or(FieldRole::Editor);
        if spec.public
            && (min_view == FieldRole::Admin
                || acl.public_exposure == Some(PublicExposure::Private))
        {
            return Err(
                "invalid_field_acl: An Options field with public = true must have min_view_role = editor and must not set public_exposure = private.",
            );
        }
        if !spec.public && acl.public_exposure == Some(PublicExposure::Public) {
            return Err(
                "invalid_field_acl: An Options field with public = false must not set public_exposure = public.",
            );
        }
    }

    if spec.show_in_list && (ctx != FieldContext::Content || !ft.is_scalar_listable()) {
        return Err("show_in_list is only valid on scalar Content fields.");
    }
    if spec.public && (ctx != FieldContext::Options || ft.is_ui_only()) {
        return Err("The public attribute is only valid on Options data fields.");
    }
    if spec.translatable && (ctx != FieldContext::Options || ft.is_ui_only()) {
        return Err("The translatable attribute is only valid on Options data fields in Phase 1.");
    }
    if spec.responsive {
        if ctx != FieldContext::StudioBlock || in_group || in_repeater {
            return Err("responsive is only supported at the top level of StudioBlock.");
        }
        let allowed_resp =
            matches!(
                ft,
                FieldType::Number | FieldType::Range | FieldType::RadioButtons | FieldType::Spacing
            ) || (ft == FieldType::Select && !spec.multiple && spec.options_source.is_none());
        if !allowed_resp {
            return Err("This field type does not support responsive.");
        }
    }
    if spec.css_var.is_some() {
        if ctx != FieldContext::StudioBlock || in_repeater {
            return Err("css_var is only supported in StudioBlock (outside repeaters).");
        }
        let allowed_css = match ft {
            FieldType::Number
            | FieldType::Range
            | FieldType::RadioButtons
            | FieldType::Color
            | FieldType::Spacing => true,
            FieldType::Select => !spec.multiple && spec.options_source.is_none(),
            FieldType::Media => spec.effective_media_kind() == MediaFieldKind::Image,
            _ => false,
        };
        if !allowed_css {
            return Err("The current field type or configuration does not support css_var.");
        }
        collect_css_var(spec.css_var.as_deref(), seen_css_vars)?;
    }

    if spec.unit.is_some() {
        let allowed_unit = ft == FieldType::Spacing
            || (ctx == FieldContext::StudioBlock
                && matches!(ft, FieldType::Number | FieldType::Range));
        if !allowed_unit {
            return Err("unit only applies to spacing or number/range in StudioBlock.");
        }
    }
    if spec.property.is_some() && ft != FieldType::Spacing {
        return Err("The property attribute only applies to spacing.");
    }
    if spec.options_source.is_some()
        && (ft != FieldType::Select || ctx != FieldContext::StudioBlock || in_repeater)
    {
        return Err("options_source only applies to select outside repeaters in StudioBlock.");
    }
    if spec.taxonomy_from_field.is_some()
        && (ft != FieldType::TermRef || ctx != FieldContext::StudioBlock || in_repeater)
    {
        return Err(
            "taxonomy_from_field only applies to term_ref outside repeaters in StudioBlock.",
        );
    }
    if spec.sync_entry_terms {
        if ctx != FieldContext::Content
            || ft != FieldType::TermRef
            || in_group
            || in_repeater
            || spec.taxonomy_from_field.is_some()
        {
            return Err(
                "sync_entry_terms only applies to top-level term_ref fields in Content with a fixed taxonomy.",
            );
        }
        if spec.effective_acl().1 == FieldRole::Admin {
            return Err(
                "invalid_field_acl: A term_ref field with sync_entry_terms enabled must not set min_edit_role = admin.",
            );
        }
    }

    Ok(())
}
