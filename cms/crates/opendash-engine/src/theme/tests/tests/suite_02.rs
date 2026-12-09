use super::*;

#[test]
fn check_theme_path_validates_dir_zip_and_security_boundaries() {
    use std::io::Write as _;
    use zip::write::SimpleFileOptions;

    let starter_dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../opendash-server/src/builtin_themes/opendash-starter");
    let summary = check_theme_path(&starter_dir).expect("opendash-starter must pass");
    assert!(summary.ok);
    assert_eq!(summary.theme_id, "opendash-starter");
    assert!(!summary.templates.is_empty());
    assert!(summary.parts.windows(2).all(|w| w[0] <= w[1]));
    assert!(summary.templates.windows(2).all(|w| w[0] <= w[1]));

    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let tmp_root = std::env::temp_dir().join(format!(
        "opendash-check-theme-{}-{nanos}",
        std::process::id()
    ));
    std::fs::create_dir_all(&tmp_root).unwrap();

    // Build minimal valid theme dir + test binary zip with non-.zip extension.
    let valid_dir = tmp_root.join("valid-theme");
    std::fs::create_dir_all(valid_dir.join("assets")).unwrap();
    let manifest_bytes = br#"{"manifest_version":1,"theme_id":"cli-sample","name":"CLI Sample","version":"1.0.0","templates":[{"kind":"index","file":"index.html"}],"assets":["assets/main.css"],"options":[{"key":"cta","label":"CTA","type":"text","default":"Hi"}]}"#;
    let index_source = full_theme_root(
        "<main><h1>{{ site.title }}</h1>{% for e in entries %}<a href=\"{{ e.url }}\">{{ e.title }}</a>{% endfor %}</main>",
        false,
    );
    let index_bytes = index_source.as_bytes();
    let css_bytes = b"body { color: #111; }";
    std::fs::write(valid_dir.join("theme.json"), manifest_bytes).unwrap();
    std::fs::write(valid_dir.join("index.html"), index_bytes).unwrap();
    std::fs::write(valid_dir.join("assets/main.css"), css_bytes).unwrap();
    std::fs::write(valid_dir.join("README.md"), b"# Sample Theme Docs\n").unwrap();

    let dir_summary = check_theme_path(&valid_dir).expect("valid dir passes");
    assert_eq!(dir_summary.theme_id, "cli-sample");
    assert_eq!(dir_summary.options_count, 1);
    assert_eq!(dir_summary.assets, vec!["assets/main.css"]);

    // Subdirectory README.md must still be rejected by offline CLI check.
    let sub_readme_dir = tmp_root.join("sub-readme-theme");
    std::fs::create_dir_all(sub_readme_dir.join("assets")).unwrap();
    std::fs::write(sub_readme_dir.join("theme.json"), manifest_bytes).unwrap();
    std::fs::write(sub_readme_dir.join("index.html"), index_bytes).unwrap();
    std::fs::write(sub_readme_dir.join("assets/main.css"), css_bytes).unwrap();
    std::fs::write(sub_readme_dir.join("assets/README.md"), b"# Not Allowed\n").unwrap();
    assert!(check_theme_path(&sub_readme_dir).is_err());

    // ZIP package without `.zip` extension must still validate via magic/file read.
    let bin_zip_path = tmp_root.join("cli-sample.bundle");
    {
        let f = std::fs::File::create(&bin_zip_path).unwrap();
        let mut zw = zip::ZipWriter::new(f);
        let opts = SimpleFileOptions::default();
        zw.start_file("theme.json", opts).unwrap();
        zw.write_all(manifest_bytes).unwrap();
        zw.start_file("index.html", opts).unwrap();
        zw.write_all(index_bytes).unwrap();
        zw.start_file("assets/main.css", opts).unwrap();
        zw.write_all(css_bytes).unwrap();
        zw.finish().unwrap();
    }
    let zip_summary = check_theme_path(&bin_zip_path).expect("non-.zip zip passes");
    assert_eq!(zip_summary.theme_id, "cli-sample");

    // Minimal 4-field manifest auto-discovers templates/parts/layouts/patterns/assets and ignores root dev files.
    let auto_dir = tmp_root.join("auto-theme");
    std::fs::create_dir_all(auto_dir.join("assets")).unwrap();
    std::fs::create_dir_all(auto_dir.join("template-part")).unwrap();
    std::fs::create_dir_all(auto_dir.join("page-layouts")).unwrap();
    std::fs::create_dir_all(auto_dir.join("patterns")).unwrap();
    std::fs::create_dir_all(auto_dir.join("partials")).unwrap();
    std::fs::create_dir_all(auto_dir.join("node_modules/pkg")).unwrap();
    std::fs::create_dir_all(auto_dir.join(".git")).unwrap();
    std::fs::write(
        auto_dir.join("theme.json"),
        br#"{"manifest_version":1,"theme_id":"auto-club","name":"Auto Club","version":"1.0.0"}"#,
    )
    .unwrap();
    let entry_source = full_theme_root("<main>{{ od_content() }}</main>", true);
    std::fs::write(auto_dir.join("index.html"), index_bytes).unwrap();
    std::fs::write(auto_dir.join("page-about.html"), entry_source.as_bytes()).unwrap();
    std::fs::write(
        auto_dir.join("template-part/header.html"),
        b"<header>H</header>",
    )
    .unwrap();
    std::fs::write(
        auto_dir.join("page-layouts/full-width.html"),
        entry_source.as_bytes(),
    )
    .unwrap();
    std::fs::write(
        auto_dir.join("patterns/club_hero.json"),
        br#"{"schema_version":1,"title":"Club Hero","category":"hero","blocks":[]}"#,
    )
    .unwrap();
    std::fs::write(
        auto_dir.join("partials/card.html"),
        b"<article>{{ title }}</article>",
    )
    .unwrap();
    std::fs::write(auto_dir.join("assets/main.css"), css_bytes).unwrap();
    std::fs::write(auto_dir.join(".DS_Store"), b"junk").unwrap();
    std::fs::write(auto_dir.join(".env"), b"DEV_ONLY=1").unwrap();
    std::fs::write(auto_dir.join(".gitignore"), b"node_modules").unwrap();
    std::fs::write(auto_dir.join("package.json"), b"{}").unwrap();
    std::fs::write(auto_dir.join("build_tailwind.mjs"), b"console.log(1)").unwrap();
    std::fs::write(
        auto_dir.join("node_modules/pkg/index.js"),
        b"module.exports={}",
    )
    .unwrap();
    std::fs::write(auto_dir.join(".git/HEAD"), b"ref: refs/heads/main").unwrap();

    let auto_summary = check_theme_path(&auto_dir).expect("minimal auto-discovered theme passes");
    assert_eq!(auto_summary.theme_id, "auto-club");
    assert!(
        auto_summary
            .templates
            .contains(&"single:type:page:slug:about".to_owned())
    );
    assert_eq!(auto_summary.parts, vec!["header"]);
    assert_eq!(auto_summary.page_layouts, vec!["full_width"]);
    assert_eq!(auto_summary.patterns, vec!["club_hero"]);
    assert_eq!(auto_summary.assets, vec!["assets/main.css"]);

    // Hidden file inside assets/ must still be rejected.
    let hidden_dir = tmp_root.join("hidden-theme");
    std::fs::create_dir_all(hidden_dir.join("assets")).unwrap();
    std::fs::write(hidden_dir.join("theme.json"), manifest_bytes).unwrap();
    std::fs::write(hidden_dir.join("index.html"), index_bytes).unwrap();
    std::fs::write(hidden_dir.join("assets/.hidden.png"), b"png").unwrap();
    assert!(check_theme_path(&hidden_dir).is_err());

    // Depth > MAX_THEME_DIR_DEPTH (16) rejection.
    let deep_dir = tmp_root.join("deep-theme");
    let mut nested = deep_dir.clone();
    for i in 0..=16 {
        nested = nested.join(format!("d{i}"));
    }
    std::fs::create_dir_all(&nested).unwrap();
    std::fs::write(deep_dir.join("theme.json"), manifest_bytes).unwrap();
    assert!(check_theme_path(&deep_dir).is_err());

    // Oversized text file rejection.
    let big_dir = tmp_root.join("big-theme");
    std::fs::create_dir_all(&big_dir).unwrap();
    std::fs::write(big_dir.join("theme.json"), manifest_bytes).unwrap();
    std::fs::write(
        big_dir.join("index.html"),
        vec![b'x'; crate::package::V2_MAX_THEME_TEMPLATE_TEXT_BYTES + 1],
    )
    .unwrap();
    assert!(check_theme_path(&big_dir).is_err());

    // Oversized ZIP rejection (theme 64 MiB limit; shared plugin/backup ZIP remains 8 MiB).
    assert_eq!(crate::package::V2_MAX_ZIP_BYTES, 8 * 1024 * 1024);
    let big_zip = tmp_root.join("big.zip");
    std::fs::write(
        &big_zip,
        vec![0u8; crate::package::V2_MAX_THEME_ZIP_BYTES + 1],
    )
    .unwrap();
    assert!(check_theme_path(&big_zip).is_err());

    // Internal symlink rejection (Unix).
    #[cfg(unix)]
    {
        let sym_dir = tmp_root.join("sym-theme");
        std::fs::create_dir_all(&sym_dir).unwrap();
        std::fs::write(sym_dir.join("theme.json"), manifest_bytes).unwrap();
        std::os::unix::fs::symlink(valid_dir.join("index.html"), sym_dir.join("index.html"))
            .unwrap();
        assert!(check_theme_path(&sym_dir).is_err());
    }

    // Unsafe template template rejection returns structured file:line:col diagnostics.
    let bad_tpl = tmp_root.join("bad-tpl");
    std::fs::create_dir_all(&bad_tpl).unwrap();
    std::fs::write(
        bad_tpl.join("theme.json"),
        br#"{"manifest_version":1,"theme_id":"bad-tpl","name":"Bad","version":"1.0.0","templates":[{"kind":"index","file":"index.html"}]}"#,
    )
    .unwrap();
    std::fs::write(
        bad_tpl.join("index.html"),
        b"<div>1</div>\n<main>\n{% if broken %}\n</main>",
    )
    .unwrap();
    let err = check_theme_path_detailed(&bad_tpl).expect_err("broken template must fail");
    assert!(!err.diagnostics.is_empty());
    assert_eq!(err.diagnostics[0].file, "index.html");
    assert!(err.diagnostics[0].line.is_some());

    let _ = std::fs::remove_dir_all(&tmp_root);
}

#[test]
fn full_document_integration_preparation_precedes_neutral_template_compilation() {
    let source = r#"<!doctype html><html><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">{{ od_head() }}</head><body><main><!-- od:layout {"key":"main"} --><!-- /od:layout --></main>{{ od_footer() }}</body></html>"#;
    let prepared = prepare_template_root_for_compile(source).unwrap();
    assert!(!prepared.contains("od_head()"));
    assert!(!prepared.contains("od:layout"));
    let compiled = crate::template_sec::validate_and_compile_template_composition_with_theme_urls(
        "index.html",
        &prepared,
        &BTreeMap::new(),
        crate::template_sec::TemplateContentKind::Entry,
        &crate::template_sec::ThemeUrlPolicy::default(),
    )
    .unwrap();
    let rendered = compiled
        .render(
            crate::template_sec::json_to_safe_value(&serde_json::json!({})),
            Some("<p>Listing layout</p>"),
        )
        .unwrap();
    assert!(rendered.contains("<main><p>Listing layout</p></main>"));
    assert!(rendered.contains(crate::document::FULL_HEAD_MARKER));
}
