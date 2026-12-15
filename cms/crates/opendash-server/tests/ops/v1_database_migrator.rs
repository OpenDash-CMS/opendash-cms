use std::process::Command;
#[test]
fn rejects_global_overrides_and_malformed_commands_without_bootstrap() {
    let root = std::env::temp_dir().join(format!("absent-v1-{}", std::process::id()));
    assert!(!root.exists());
    let path = root.to_str().unwrap();
    for flags in [
        vec!["--site", path, "migrate-v1", "plan"],
        vec!["migrate-v1", "plan", "--site-root", path],
        vec!["migrate-v1", "plan", "--help", "--bad"],
        vec!["migrate-v1", "build", "--source", path],
        vec!["migrate-v1", "verify", "--recover-receipt"],
        vec!["migrate-v1", "plan", "--plan", path, "--plan", path],
    ] {
        let result = Command::new(env!("CARGO_BIN_EXE_opendash"))
            .args(&flags)
            .output()
            .unwrap();
        assert_eq!(result.status.code(), Some(3), "{flags:?}");
        let response: serde_json::Value = serde_json::from_slice(&result.stdout).unwrap();
        assert_eq!(response["diagnostics"][0]["code"], "invalid_invocation");
        assert!(!response.to_string().contains(path));
        assert!(!root.exists());
    }
}
#[test]
fn help_never_starts_a_site() {
    for overridden in [true, false] {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_opendash"));
        cmd.args(["migrate-v1", "--help"])
            .env_remove("OPENDASH_SITE_ROOT")
            .env_remove("OPENDASH_DB_PATH");
        if overridden {
            cmd.env("OPENDASH_SITE_ROOT", "ignored");
        }
        let out = cmd.output().unwrap();
        assert_eq!(out.status.code(), Some(if overridden { 3 } else { 0 }));
        if !overridden {
            assert!(String::from_utf8_lossy(&out.stdout).contains("--snapshot-manifest"));
        }
    }
}
