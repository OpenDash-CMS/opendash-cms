use super::*;

#[test]
fn validates_canonical_keys_and_rejects_traversal_and_case_collisions() {
    let h = "a".repeat(64);
    assert!(validate_logical_key(BackupFileKind::Db, "db/main.sqlite").is_ok());
    assert!(validate_logical_key(BackupFileKind::PortableConfig, "config/site.json").is_ok());
    assert!(
        validate_logical_key(BackupFileKind::MediaOriginal, &format!("media/aa/{h}.png")).is_ok()
    );
    assert!(
        validate_logical_key(
            BackupFileKind::MediaThumbnail,
            &format!("media/aa/{h}.thumb.png")
        )
        .is_ok()
    );
    let smtp_json = format!("secrets/smtp/{h}.json");
    assert!(validate_logical_key(BackupFileKind::SmtpSecret, &smtp_json).is_ok());
    assert!(
        validate_logical_key(
            BackupFileKind::ExtensionSecret,
            &format!("secrets/plugins/demo-plugin/{h}.json")
        )
        .is_ok()
    );
    assert!(
        validate_logical_key(
            BackupFileKind::ExtensionSecret,
            &format!("secrets/themes/demo-theme/{h}.json")
        )
        .is_ok()
    );
    assert!(
        validate_logical_key(
            BackupFileKind::AuthSecret,
            &format!("secrets/auth/{h}.json")
        )
        .is_ok()
    );
    assert!(validate_logical_key(BackupFileKind::AuthSecret, &smtp_json).is_err());
    assert!(
        validate_logical_key(BackupFileKind::AuthSecret, &format!("secrets/auth/{h}.bin")).is_err()
    );
    let bad_ext = format!("secrets/plugins/BAD_ID/{h}.json");
    let chk =
        |kind, key: &str, ok| assert_eq!(validate_logical_key(kind, key).is_ok(), ok, "{key}");
    chk(BackupFileKind::ExtensionSecret, &smtp_json, false);
    chk(BackupFileKind::ExtensionSecret, &bad_ext, false);
    chk(
        BackupFileKind::ExtensionSecret,
        "secrets/plugins/demo-plugin/not-hex.json",
        false,
    );
    chk(BackupFileKind::Db, "db/../main.sqlite", false);
    chk(BackupFileKind::Db, "db/CON", false);
    chk(BackupFileKind::MediaOriginal, "media/aa/CON.png", false);
    chk(
        BackupFileKind::LanguagePack,
        "languages/core/opendash-vi.mo",
        true,
    );
    chk(
        BackupFileKind::LanguagePack,
        "languages/themes/starter-fr.po",
        true,
    );
    chk(
        BackupFileKind::LanguagePack,
        "languages/other/foo.mo",
        false,
    );
    chk(
        BackupFileKind::LanguagePack,
        "languages/core/foo.json",
        false,
    );
}

#[test]
fn canonicalizes_trusted_origin_and_rejects_invalid_parts() {
    for (raw, want) in [
        ("https://cms.example.com/", "https://cms.example.com"),
        ("HTTPS://CMS.Example.COM:443/", "https://cms.example.com"),
        ("http://cms.example.com:80", "http://cms.example.com"),
        (
            "https://cms.example.com:8443/",
            "https://cms.example.com:8443",
        ),
    ] {
        assert_eq!(canonicalize_trusted_origin(raw).unwrap(), want);
    }
    for bad in [
        "https://user:pass@cms.example.com",
        "https://cms.example.com/admin",
        "https://cms.example.com//",
        "https://cms.example.com/?a=1",
        "https://cms.example.com/#frag",
        "ftp://cms.example.com",
        "   ",
    ] {
        assert!(canonicalize_trusted_origin(bad).is_err(), "{bad}");
    }
}

#[test]
fn validates_csp_extra_origins_strictly() {
    let mut cfg = PortableRuntimeConfigV1::default();
    cfg.csp_extra_script_origins = vec!["https://cdn.example.com/".into()];
    cfg.csp_extra_style_origins = vec!["https://fonts.example.com:8443".into()];
    assert!(cfg.validate().is_ok());
    for bad in ["http://cdn.example.com", "https://*.example.com"] {
        cfg.csp_extra_script_origins = vec![bad.into()];
        assert!(cfg.validate().is_err());
    }
    cfg.csp_extra_script_origins = (0..17)
        .map(|i| format!("https://c{i}.example.com"))
        .collect();
    assert!(cfg.validate().is_err());
}

#[test]
fn validates_hub_backup_record_bounds_and_portable_config_default() {
    let parsed: PortableRuntimeConfigV1 =
        serde_json::from_str(r#"{"version":1,"listen_ip":"127.0.0.1","port":18766,"trusted_public_origin":null,"log_level":"info","recovery_safe_mode":false}"#).unwrap();
    assert!(!parsed.hub_mode);
    let h = "c".repeat(64);
    assert!(
        validate_logical_key(
            BackupFileKind::HubVaultFile,
            &format!("hub-vault/packages/themes/{h}.zip")
        )
        .is_ok()
    );
    assert!(
        validate_logical_key(
            BackupFileKind::PublishedFeedFile,
            "updates/v1/releases/seq-1/index.json.sig"
        )
        .is_ok()
    );
    assert!(
        crate::hub::validate_hub_record_size(
            BackupFileKind::HubVaultFile,
            &format!("hub-vault/packages/plugins/{h}.zip"),
            6 * 1024 * 1024
        )
        .is_err()
    );
    assert!(
        crate::hub::validate_hub_record_size(
            BackupFileKind::PublishedFeedFile,
            "updates/v1/index.json.sig",
            5 * 1024
        )
        .is_err()
    );
}
