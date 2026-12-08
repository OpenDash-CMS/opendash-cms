use super::*;

#[test]
fn validates_generation_id_and_hub_backup_keys() {
    assert!(valid_hub_generation_id("gen-0001_ab"));
    assert!(valid_hub_generation_id("seq-42"));
    assert!(!valid_hub_generation_id(""));
    assert!(!valid_hub_generation_id("-bad"));
    assert!(!valid_hub_generation_id("bad_"));
    assert!(!valid_hub_generation_id("../evil"));

    let h = "b".repeat(64);
    assert!(validate_hub_vault_key(&format!("hub-vault/packages/themes/{h}.zip")).is_ok());
    assert!(validate_hub_vault_key(&format!("hub-vault/packages/plugins/{h}.zip")).is_ok());
    assert!(validate_hub_vault_key("hub-vault/packages/themes/not-hex.zip").is_err());
    assert!(validate_hub_vault_key(&format!("hub-vault/.incoming/{h}.zip")).is_err());

    for ok in [
        "cloud-library/v1/CURRENT",
        "cloud-library/v1/PREV",
        "cloud-library/v1/index.json",
        "cloud-library/v1/releases/gen-1/items/hero-split.json",
        "cloud-library/v1/releases/gen-1/previews/hero-split.webp",
        "updates/v1/CURRENT",
        "updates/v1/index.json",
        "updates/v1/index.json.sig",
        "updates/v1/releases/seq-2/index.json.sig",
        "updates/v1/releases/seq-2/packages/themes/official-1.0.0.zip",
        "updates/v1/packages/plugins/demo-plugin-1.2.3.zip",
    ] {
        assert!(validate_published_feed_key(ok).is_ok(), "should allow {ok}");
    }

    for bad in [
        "cloud-library/v1/.staging-1/index.json",
        "cloud-library/v1/packages/themes/evil.zip",
        "updates/v1/packages/themes/not-a-zip.json",
        "updates/v1/releases/.bad/index.json",
        "updates/v1/secret.key",
    ] {
        assert!(
            validate_published_feed_key(bad).is_err(),
            "should reject {bad}"
        );
    }
}
