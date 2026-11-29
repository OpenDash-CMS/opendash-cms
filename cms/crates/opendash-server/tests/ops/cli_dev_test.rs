use std::process::Command;

fn opendash_bin() -> &'static str {
    env!("CARGO_BIN_EXE_opendash")
}

#[test]
fn cli_help_and_version_exit_zero() {
    for args in [
        &["--help"][..],
        &["serve", "--help"][..],
        &["--version"][..],
    ] {
        let out = Command::new(opendash_bin())
            .args(args)
            .output()
            .expect("run opendash");
        assert!(
            out.status.success(),
            "args {:?} failed: {}",
            args,
            String::from_utf8_lossy(&out.stderr)
        );
        let stdout = String::from_utf8_lossy(&out.stdout);
        assert!(!stdout.trim().is_empty());
    }
}

#[test]
fn cli_new_check_and_pack_theme_and_plugin_roundtrip() {
    let tmp_dir =
        std::env::temp_dir().join(format!("opendash-cli-dev-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp_dir);
    std::fs::create_dir_all(&tmp_dir).expect("create temp dir");

    // 1. Theme V1: new -> check -> pack -> check zip
    let theme_dir = tmp_dir.join("my-blog");
    let new_theme = Command::new(opendash_bin())
        .args(["new", "theme", "my-blog", "--dir"])
        .arg(&theme_dir)
        .output()
        .expect("new theme");
    assert!(
        new_theme.status.success(),
        "{}",
        String::from_utf8_lossy(&new_theme.stderr)
    );

    let check_theme = Command::new(opendash_bin())
        .args(["check", "theme"])
        .arg(&theme_dir)
        .output()
        .expect("check theme");
    assert!(
        check_theme.status.success(),
        "{}",
        String::from_utf8_lossy(&check_theme.stdout)
    );

    // Add ignored files to verify `pack` filters them out cleanly
    std::fs::create_dir_all(theme_dir.join(".git")).unwrap();
    std::fs::write(theme_dir.join(".git/HEAD"), "ref: refs/heads/main\n").unwrap();
    std::fs::write(theme_dir.join(".DS_Store"), "junk").unwrap();

    let theme_zip = tmp_dir.join("my-blog.zip");
    let pack_theme = Command::new(opendash_bin())
        .args(["pack", "theme"])
        .arg(&theme_dir)
        .arg("--out")
        .arg(&theme_zip)
        .output()
        .expect("pack theme");
    assert!(
        pack_theme.status.success(),
        "{}",
        String::from_utf8_lossy(&pack_theme.stderr)
    );
    assert!(theme_zip.is_file());

    let check_theme_zip = Command::new(opendash_bin())
        .args(["check", "theme"])
        .arg(&theme_zip)
        .output()
        .expect("check theme zip");
    assert!(check_theme_zip.status.success());

    // 2. Plugin JS: new -> check -> pack -> check zip
    let plugin_dir = tmp_dir.join("my-plugin");
    let new_plugin = Command::new(opendash_bin())
        .args(["new", "plugin", "my-plugin", "--lang", "js", "--dir"])
        .arg(&plugin_dir)
        .output()
        .expect("new plugin js");
    assert!(
        new_plugin.status.success(),
        "{}",
        String::from_utf8_lossy(&new_plugin.stderr)
    );

    let check_plugin = Command::new(opendash_bin())
        .args(["check", "plugin"])
        .arg(&plugin_dir)
        .output()
        .expect("check plugin");
    assert!(
        check_plugin.status.success(),
        "{}",
        String::from_utf8_lossy(&check_plugin.stdout)
    );

    let plugin_zip = tmp_dir.join("my-plugin.zip");
    let pack_plugin = Command::new(opendash_bin())
        .args(["pack", "plugin"])
        .arg(&plugin_dir)
        .arg("--out")
        .arg(&plugin_zip)
        .output()
        .expect("pack plugin");
    assert!(
        pack_plugin.status.success(),
        "{}",
        String::from_utf8_lossy(&pack_plugin.stderr)
    );
    assert!(plugin_zip.is_file());

    // 3. Plugin Rust & AS scaffolds
    for (slug, lang, expected_file) in [
        ("rust-plug", "rust", "Cargo.toml"),
        ("as-plug", "as", "assembly/index.ts"),
    ] {
        let dir = tmp_dir.join(slug);
        let out = Command::new(opendash_bin())
            .args(["new", "plugin", slug, "--lang", lang, "--dir"])
            .arg(&dir)
            .output()
            .expect("new plugin");
        assert!(out.status.success());
        assert!(dir.join(expected_file).is_file());
    }
    let _ = std::fs::remove_dir_all(&tmp_dir);
}
