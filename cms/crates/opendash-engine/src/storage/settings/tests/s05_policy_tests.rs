use super::*;
use opendash_core::{
    backup::PortableRuntimeConfigV1,
    runtime_policies::{PublicCspMode, UnfilteredHtmlPolicy},
};
use sqlx::SqlitePool;

async fn setup_settings_db() -> SqlitePool {
    let db = SqlitePool::connect("sqlite::memory:").await.unwrap();
    crate::storage::content::preflight_builtin_key_collisions(&db)
        .await
        .unwrap();
    crate::storage::migrator().run(&db).await.unwrap();
    db
}

#[tokio::test]
async fn security_policies_sync_general_bootstrap_secondary_lock_and_safe_mode() {
    let db = setup_settings_db().await;
    let runtime = PortableRuntimeConfigV1::default();

    let initial = get_general_for_locale_with_policies(&db, None, &runtime, false)
        .await
        .unwrap();
    assert_eq!(initial.public_csp_mode, PublicCspMode::Off);
    assert_eq!(
        initial.unfiltered_html_policy,
        UnfilteredHtmlPolicy::AdminAndEditor
    );
    assert!(!initial.recovery_safe_mode);

    let boot_initial = get_admin_i18n_bootstrap_with_policies(&db, None, &runtime, false)
        .await
        .unwrap();
    assert_eq!(boot_initial.public_csp_mode, PublicCspMode::Off);
    assert_eq!(
        boot_initial.unfiltered_html_policy,
        UnfilteredHtmlPolicy::AdminAndEditor
    );
    assert!(!boot_initial.recovery_safe_mode);

    let make_input =
        |csp: Option<PublicCspMode>, html: Option<UnfilteredHtmlPolicy>| GeneralSettingsInput {
            site_title: initial.site_title.clone(),
            tagline: initial.tagline.clone(),
            timezone: initial.timezone.clone(),
            public_csp_mode: csp,
            unfiltered_html_policy: html,
            ..Default::default()
        };

    let SaveOutcome::Saved(saved) = save_general_for_locale_with_policies(
        &db,
        None,
        make_input(
            Some(PublicCspMode::Strict),
            Some(UnfilteredHtmlPolicy::AdminOnly),
        ),
        initial.version,
        &runtime,
        false,
    )
    .await
    .unwrap() else {
        panic!("expected primary locale security policy save to succeed");
    };
    assert_eq!(saved.public_csp_mode, PublicCspMode::Strict);
    assert_eq!(
        saved.unfiltered_html_policy,
        UnfilteredHtmlPolicy::AdminOnly
    );

    let boot_updated = get_admin_i18n_bootstrap_with_policies(&db, None, &runtime, false)
        .await
        .unwrap();
    assert_eq!(boot_updated.public_csp_mode, PublicCspMode::Strict);
    assert_eq!(
        boot_updated.unfiltered_html_policy,
        UnfilteredHtmlPolicy::AdminOnly
    );

    sqlx::query(
        "INSERT INTO site_locales (code, bcp47_tag, label, direction, is_default, enabled, position)
         VALUES ('en', 'en', 'English', 'ltr', 0, 1, 1)",
    )
    .execute(&db)
    .await
    .unwrap();
    let secondary = get_general_for_locale_with_policies(&db, Some("en"), &runtime, false)
        .await
        .unwrap();
    assert_eq!(secondary.public_csp_mode, PublicCspMode::Strict);
    assert!(matches!(
        save_general_for_locale_with_policies(
            &db,
            Some("en"),
            make_input(
                Some(PublicCspMode::Off),
                Some(UnfilteredHtmlPolicy::AdminOnly)
            ),
            secondary.version,
            &runtime,
            false,
        )
        .await
        .unwrap(),
        SaveOutcome::SecondarySecurityPolicyLocked
    ));

    let safe_general = get_general_for_locale_with_policies(&db, None, &runtime, true)
        .await
        .unwrap();
    assert_eq!(safe_general.public_csp_mode, PublicCspMode::Strict);
    assert_eq!(
        safe_general.unfiltered_html_policy,
        UnfilteredHtmlPolicy::None
    );
    assert!(safe_general.recovery_safe_mode);

    let safe_boot = get_admin_i18n_bootstrap_with_policies(&db, None, &runtime, true)
        .await
        .unwrap();
    assert_eq!(safe_boot.public_csp_mode, PublicCspMode::Strict);
    assert_eq!(safe_boot.unfiltered_html_policy, UnfilteredHtmlPolicy::None);
    assert!(safe_boot.recovery_safe_mode);
}
