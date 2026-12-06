use std::collections::BTreeMap;

use url::Url;

use super::*;

#[test]
fn semver_ordering_and_prerelease_rules() {
    let a = SemverVersion::parse("0.2.0-alpha.1").unwrap();
    let b = SemverVersion::parse("0.2.0-alpha.beta").unwrap();
    let c = SemverVersion::parse("0.2.0-rc.1+build.42").unwrap();
    let d = SemverVersion::parse("0.2.0").unwrap();
    assert!(a < b);
    assert!(b < c);
    assert!(c < d);
    assert_eq!(
        SemverVersion::parse("1.2.3+exp.1").unwrap(),
        SemverVersion::parse("1.2.3+exp.2").unwrap()
    );
    assert!(!cms_satisfies_min_version_strict("0.2.0-rc.1", Some("0.2.0")).unwrap());
    assert!(cms_satisfies_min_version_strict("0.2.0", Some("0.2.0")).unwrap());
    assert!(cms_satisfies_min_version_strict("0.2.0", None).unwrap());
}

#[test]
fn auto_update_and_major_confirm_rules() {
    assert!(is_auto_update_eligible("1.0.0", "1.4.2").unwrap());
    assert!(!is_auto_update_eligible("1.0.0", "2.0.0").unwrap());
    assert!(!is_auto_update_eligible("1.0.0", "1.1.0-rc.1").unwrap());
    assert!(!is_auto_update_eligible("1.2.0", "1.1.9").unwrap());

    assert!(is_auto_update_eligible("0.1.0", "0.1.5").unwrap());
    assert!(!is_auto_update_eligible("0.1.0", "0.2.0").unwrap());
    assert!(!is_auto_update_eligible("0.1.0", "1.0.0").unwrap());

    assert!(requires_major_upgrade_confirm("1.2.0", "2.0.0").unwrap());
    assert!(requires_major_upgrade_confirm("0.1.0", "0.2.0").unwrap());
    assert!(requires_major_upgrade_confirm("1.0.0", "1.1.0-beta.1").unwrap());
    assert!(!requires_major_upgrade_confirm("1.0.0", "1.2.0").unwrap());
    assert!(!requires_major_upgrade_confirm("0.1.0", "0.1.3").unwrap());
}

#[test]
fn safe_update_url_blocks_traversal_query_fragment_and_cross_origin() {
    let base = Url::parse("https://opendashcms.com/updates/v1/").unwrap();
    let ok = resolve_safe_update_url(&base, "packages/themes/editorial-folio-1.0.1.zip").unwrap();
    assert_eq!(
        ok.as_str(),
        "https://opendashcms.com/updates/v1/packages/themes/editorial-folio-1.0.1.zip"
    );

    for bad in [
        "",
        "packages/themes/foo.zip?token=1",
        "packages/themes/foo.zip#frag",
        "../cloud-library/v1/index.json",
        "/other/packages/themes/foo.zip",
        "https://evil.example/updates/v1/packages/themes/foo.zip",
        "https://user@opendashcms.com/updates/v1/packages/themes/foo.zip",
        "packages\\themes\\foo.zip",
        "%2e%2e/foo.zip",
    ] {
        assert!(resolve_safe_update_url(&base, bad).is_err(), "{bad}");
    }
}

#[test]
fn validate_index_checks_fields_and_bounds() {
    let base = Url::parse("https://opendashcms.com/updates/v1/").unwrap();
    let hex = "a".repeat(64);
    let idx = UpdatesIndexV1 {
        schema_version: 1,
        sequence: 3,
        generated_at: "2026-12-06T00:00:00Z".into(),
        expires_at: "2026-12-13T00:00:00Z".into(),
        core: CoreReleaseChannelV1 {
            latest_version: "0.2.0".into(),
            released_at: Some("2026-12-06T00:00:00Z".into()),
            security_advisory: false,
            release_url: "https://github.com/thientran2359/opendash-cms/releases/tag/v0.2.0".into(),
            changelog_highlights: vec!["Faster package updates".into()],
        },
        packages: vec![OfficialPackageReleaseV1 {
            kind: OfficialPackageKind::Plugin,
            package_id: "opendash-seo".into(),
            slug: "opendash-seo".into(),
            name: "OpenDash SEO".into(),
            version: "1.0.1".into(),
            min_cms_version: Some("0.1.1".into()),
            released_at: None,
            security_advisory: true,
            changelog_summary: Some("Fixes canonical tags".into()),
            release_url: Some("https://opendashcms.com/plugins/opendash-seo".into()),
            download_url: "packages/plugins/opendash-seo-1.0.1.zip".into(),
            zip_sha256: hex.clone(),
            zip_size_bytes: 2048,
            content_digest: hex.clone(),
            known_version_digests: BTreeMap::from([("1.0.0".into(), "b".repeat(64))]),
        }],
    };
    validate_updates_index(&idx, &base).unwrap();

    let mut oversize = idx.clone();
    oversize.packages[0].zip_size_bytes = MAX_PLUGIN_UPDATE_ZIP_BYTES + 1;
    assert_eq!(
        validate_updates_index(&oversize, &base),
        Err(UpdatesCoreError::InvalidZipSize)
    );
}
