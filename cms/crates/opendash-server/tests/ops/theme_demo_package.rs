use opendash_core::{
    blueprint::BlueprintApplyMode,
    theme::{TemplateCandidate, TemplateCandidateKind},
};
use opendash_engine::storage::{
    blueprint::apply_blueprint,
    init_db_with_template_option,
    overrides::{get_template_document, save_typed_override_fenced},
    storage_layout::initialize_new_layout_with_bootstrap,
    theme::ensure_default_starter_theme,
};
use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};

struct Temp(PathBuf);
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

async fn setup(site: &Path, author: bool) {
    let themes = site.join("themes");
    super::blueprint_offline_seeding_v2::install_wave1_theme(&themes);
    let db = init_db_with_template_option(&site.join("database/opendash.sqlite"), false)
        .await
        .unwrap();
    initialize_new_layout_with_bootstrap(&db, None, None)
        .await
        .unwrap();
    ensure_default_starter_theme(&db, &themes).await.unwrap();
    let bp = serde_json::from_value(
        json!({"blueprint_version":1,"theme":{"activate":"folder:wave1-demo"}}),
    )
    .unwrap();
    apply_blueprint(&db, &themes, &bp, BlueprintApplyMode::Upsert, false)
        .await
        .unwrap();
    if author {
        for key in [None, Some("header")] {
            let mut target = TemplateCandidate::new(if key.is_none() {
                TemplateCandidateKind::Index
            } else {
                TemplateCandidateKind::Part
            });
            target.part_key = key.map(str::to_owned);
            let snapshot = get_template_document(&db, &themes, &target, None)
                .await
                .unwrap();
            let doc = snapshot.document.unwrap();
            save_typed_override_fenced(
                &db,
                &themes,
                &target,
                &doc,
                None,
                &snapshot.source_token,
                snapshot.region_key.as_deref(),
            )
            .await
            .unwrap();
        }
    }
    db.close().await;
}
fn run(site: &Path, dir: &Path, verb: &str, args: &[&str], ok: bool) -> Value {
    let output = Command::new(env!("CARGO_BIN_EXE_opendash"))
        .env_remove("OPENDASH_DB_PATH")
        .arg("--site")
        .arg(site)
        .args(["theme", "demo", verb])
        .arg(dir)
        .args(args)
        .arg("--json")
        .output()
        .unwrap();
    let text = String::from_utf8(output.stdout).unwrap();
    assert_eq!(
        output.status.success(),
        ok,
        "{text} {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let result: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(result["ok"], ok);
    assert!(!text.contains(site.to_str().unwrap()));
    result
}
#[tokio::test]
async fn offline_roundtrip_and_rejections() {
    let root = std::env::temp_dir().canonicalize().unwrap().join(format!(
        "demo-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let _guard = Temp(root.clone());
    let author = root.join("author");
    let dest = root.join("dest");
    let package = root.join("package");
    let assets = package.join("assets");
    fs::create_dir_all(&assets).unwrap();
    setup(&author, true).await;
    setup(&dest, false).await;
    let mut media = vec![];
    for i in 0..90 {
        let name = format!("a{i}.png");
        image::RgbaImage::from_pixel(3, 3, image::Rgba([i, 111, 222, 255]))
            .save(assets.join(&name))
            .unwrap();
        media.push(json!({"key":format!("a{i}"),"file":name}));
    }
    media.push(json!({"key":"alias","file":"a0.png"}));
    let mut bp = json!({"blueprint_version":1,"media":media,"entries":[{"content_type":"page","slug":"demo-page","title":"Demo","fields":{"featured_image":"$media:a89"}}]});
    let file = package.join("blueprint.json");
    fs::write(&file, bp.to_string()).unwrap();
    let selection = ["--target", "part:header", "--target", "index"];
    let result = run(&author, &package, "export", &selection, true);
    assert_eq!(result["counts"]["distinct_assets"], 90);
    assert_eq!(result["batch_count"], 2);
    assert_eq!(result["targets"].as_array().unwrap().len(), 2);
    run(&author, &package, "export", &selection, false);
    let preview = run(&dest, &package, "preview", &[], true);
    let digest = preview["digest"].as_str().unwrap();
    let apply = ["--expect", digest];
    let foreign = root.join("other-site");
    setup(&foreign, false).await;
    assert_eq!(
        run(&foreign, &package, "apply", &apply, false)["code"],
        "demo_preview_stale"
    );
    fs::write(&file, format!("{} ", bp)).unwrap();
    assert_eq!(
        run(&dest, &package, "apply", &apply, false)["code"],
        "demo_preview_stale"
    );
    bp["media"][90]["title"] = json!("conflict");
    fs::write(&file, bp.to_string()).unwrap();
    run(&dest, &package, "preview", &[], false);
    bp["media"][90].as_object_mut().unwrap().remove("title");
    fs::write(&file, bp.to_string()).unwrap();
    let layouts = package.join("layouts.json");
    let saved = fs::read(&layouts).unwrap();
    let mut list: Value = serde_json::from_slice(&saved).unwrap();
    list["targets"].as_array_mut().unwrap().reverse();
    fs::write(&layouts, list.to_string()).unwrap();
    run(&dest, &package, "preview", &[], true);
    // The second target cannot install new locks or create a part cycle.
    // A subsequent clean preview must see neither the first target nor any demo content.
    let mut locked = list.clone();
    locked["targets"][1]["document"]["blocks"][0]["meta"] = json!({"edit_policy":"locked"});
    fs::write(&layouts, locked.to_string()).unwrap();
    run(&dest, &package, "preview", &[], false);
    let mut cycle = list.clone();
    cycle["targets"][1]["document"]["blocks"] =
        json!([{"id":"link-a","block_id":"core/template-part","props":{"part_key":"footer"}}]);
    cycle["targets"].as_array_mut().unwrap().push(json!({"key":"part:footer","region_key":null,"document":{
        "schema_version":1,"blocks":[{"id":"link-b","block_id":"core/template-part","props":{"part_key":"header"}}]
    }}));
    fs::write(&layouts, cycle.to_string()).unwrap();
    run(&dest, &package, "preview", &[], false);
    list["targets"][1]["document"]["blocks"][0]["block_id"] = json!("missing/broken");
    fs::write(&layouts, list.to_string()).unwrap();
    run(&dest, &package, "preview", &[], false);
    fs::write(&layouts, &saved).unwrap();
    #[cfg(unix)]
    {
        fs::rename(assets.join("a89.png"), root.join("outside.png")).unwrap();
        std::os::unix::fs::symlink(root.join("outside.png"), assets.join("a89.png")).unwrap();
        run(&dest, &package, "preview", &[], false);
        fs::remove_file(assets.join("a89.png")).unwrap();
        fs::rename(root.join("outside.png"), assets.join("a89.png")).unwrap();
    }
    assert_eq!(run(&dest, &package, "preview", &[], true)["digest"], digest);
    let result = run(&dest, &package, "apply", &apply, true);
    assert_eq!(result["batches"][0]["created"], 64);
    assert_eq!(result["batches"][1]["created"], 26);
    run(&dest, &package, "apply", &apply, false);
    let second = root.join("second");
    fs::create_dir(&second).unwrap();
    fs::write(second.join("blueprint.json"), r#"{"blueprint_version":1}"#).unwrap();
    run(&dest, &second, "export", &selection, true);
    assert_eq!(saved, fs::read(second.join("layouts.json")).unwrap());
}
