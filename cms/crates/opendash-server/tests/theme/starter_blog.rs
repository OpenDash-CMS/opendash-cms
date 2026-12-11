//! Contract of the separately installable reference theme, independent of bootstrap.
use std::{fs, path::PathBuf, process::Command};

fn package() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src/builtin_themes/opendash-starter")
}

#[test]
fn starter_blog_is_a_valid_offline_theme_without_a_plugin_or_seed_side_effect() {
    let result = Command::new(env!("CARGO_BIN_EXE_opendash"))
        .args(["check", "theme"])
        .arg(package())
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stdout)
    );
    let report: serde_json::Value = serde_json::from_slice(&result.stdout).unwrap();
    assert_eq!(report["ok"], true);
    let manifest: serde_json::Value =
        serde_json::from_slice(&fs::read(package().join("theme.json")).unwrap()).unwrap();
    assert_eq!(manifest["theme_id"], "opendash-starter");
    assert!(manifest.get("functions").is_none());
    assert!(manifest.get("sample").is_none());
}

#[test]
fn starter_blog_folder_and_packed_zip_validate_to_the_same_contract() {
    let zip = std::env::temp_dir().join(format!("starter-blog-parity-{}.zip", std::process::id()));
    use std::io::Write;
    fn add_files(
        root: &std::path::Path,
        dir: &std::path::Path,
        archive: &mut zip::ZipWriter<fs::File>,
    ) {
        for item in fs::read_dir(dir).unwrap() {
            let path = item.unwrap().path();
            if path.is_dir() {
                add_files(root, &path, archive);
            } else if matches!(
                path.file_name().and_then(|name| name.to_str()),
                Some(name) if name != "README.md" && name != ".DS_Store" && !name.ends_with(".mo")
            ) {
                archive
                    .start_file(
                        path.strip_prefix(root)
                            .unwrap()
                            .to_str()
                            .unwrap()
                            .replace('\\', "/"),
                        zip::write::SimpleFileOptions::default(),
                    )
                    .unwrap();
                archive.write_all(&fs::read(path).unwrap()).unwrap();
            }
        }
    }
    let mut archive = zip::ZipWriter::new(fs::File::create(&zip).unwrap());
    add_files(&package(), &package(), &mut archive);
    archive.finish().unwrap();
    let validate = |path: PathBuf| {
        let output = Command::new(env!("CARGO_BIN_EXE_opendash"))
            .args(["check", "theme"])
            .arg(path)
            .output()
            .unwrap();
        assert!(output.status.success());
        serde_json::from_slice::<serde_json::Value>(&output.stdout).unwrap()
    };
    assert_eq!(validate(package()), validate(zip.clone()));
    fs::remove_file(zip).unwrap();
}

#[test]
fn starter_blog_cli_rejects_an_unsafe_asset_before_packaging() {
    let dir = std::env::temp_dir().join(format!("starter-blog-invalid-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("theme.json"), br#"{"manifest_version":1,"theme_id":"invalid-starter","name":"Invalid","version":"1.0.0","assets":["assets/../secrets.txt"],"templates":[]}"#).unwrap();
    let result = Command::new(env!("CARGO_BIN_EXE_opendash"))
        .args(["check", "theme"])
        .arg(&dir)
        .output()
        .unwrap();
    fs::remove_dir_all(dir).unwrap();
    assert!(!result.status.success());
}
