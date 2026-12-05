use std::collections::BTreeMap;

use crate::media::decode_base64_bounded;
use crate::theme::{
    parse_theme_zip_detailed, theme_asset_mime, validate_binary_asset_bytes,
    validate_svg_asset_source, validate_theme_files_detailed,
};

use super::{build_theme_zip, minimal_theme_manifest};

fn minimal_dir_files() -> BTreeMap<String, Vec<u8>> {
    BTreeMap::from([
        (
            "theme.json".to_owned(),
            minimal_theme_manifest().into_bytes(),
        ),
        (
            "index.html".to_owned(),
            b"<!doctype html><html><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">{{ od_head() }}</head><body><main>{{ od_content() }}</main>{{ od_footer() }}</body></html>".to_vec(),
        ),
        (
            "single.html".to_owned(),
            b"<!doctype html><html><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">{{ od_head() }}</head><body><main>{{ od_content() }}</main>{{ od_footer() }}</body></html>".to_vec(),
        ),
        (
            "404.html".to_owned(),
            b"<!doctype html><html><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">{{ od_head() }}</head><body><main><h1>404</h1></main>{{ od_footer() }}</body></html>".to_vec(),
        ),
    ])
}

#[test]
fn open_theme_dx_allows_audio_3d_pdf_assets_and_root_docs_ignore() {
    let mut files = minimal_dir_files();
    files.insert("assets/audio.mp3".to_owned(), b"ID3demo".to_vec());
    files.insert("assets/sound.wav".to_owned(), b"RIFFdemo".to_vec());
    files.insert("assets/track.ogg".to_owned(), b"OggSdemo".to_vec());
    files.insert("assets/model.glb".to_owned(), b"glTF\x02\0\0\0".to_vec());
    files.insert(
        "assets/scene.gltf".to_owned(),
        br#"{"asset":{"version":"2.0"}}"#.to_vec(),
    );
    files.insert(
        "assets/guide.pdf".to_owned(),
        b"%PDF-1.4\n1 0 obj\n<<>>\nendobj\n".to_vec(),
    );
    files.insert(
        "assets/logo.svg".to_owned(),
        br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><style>.r{fill:red}</style><rect class="r" width="10" height="10"/></svg>"#.to_vec(),
    );

    let validated = validate_theme_files_detailed(files).expect("audio/3d/pdf/svg must validate");
    assert!(validated.files.contains_key("assets/guide.pdf"));

    // ZIP packaging ignores root *.md / *.txt while rejecting nested assets/README.md.
    let extra_zip_entries = vec![
        ("NOTES.md", b"# Theme notes\n".as_slice()),
        ("CREDITS.txt", b"MIT License\n".as_slice()),
        ("assets/audio.mp3", b"ID3demo".as_slice()),
        (
            "assets/scene.gltf",
            br#"{"asset":{"version":"2.0"}}"#.as_slice(),
        ),
        ("assets/guide.pdf", b"%PDF-1.4\n".as_slice()),
    ];
    let zip_bytes = build_theme_zip(&minimal_theme_manifest(), &extra_zip_entries);
    let parsed_zip = parse_theme_zip_detailed(&zip_bytes).expect("zip with root docs must pass");
    assert!(!parsed_zip.files.contains_key("NOTES.md"));
    assert!(!parsed_zip.files.contains_key("CREDITS.txt"));
    assert!(parsed_zip.files.contains_key("assets/guide.pdf"));

    let bad_nested_doc_zip = build_theme_zip(
        &minimal_theme_manifest(),
        &[("assets/README.md", b"# disallow subpath md".as_slice())],
    );
    assert!(parse_theme_zip_detailed(&bad_nested_doc_zip).is_err());

    assert_eq!(theme_asset_mime("assets/audio.mp3"), Some("audio/mpeg"));
    assert_eq!(theme_asset_mime("assets/sound.wav"), Some("audio/wav"));
    assert_eq!(theme_asset_mime("assets/track.ogg"), Some("audio/ogg"));
    assert_eq!(
        theme_asset_mime("assets/model.glb"),
        Some("model/gltf-binary")
    );
    assert_eq!(
        theme_asset_mime("assets/scene.gltf"),
        Some("model/gltf+json; charset=utf-8")
    );
    assert_eq!(
        theme_asset_mime("assets/guide.pdf"),
        Some("application/pdf")
    );
}

#[test]
fn open_theme_dx_rejects_bad_gltf_polyglots_svg_xss_case_collisions_and_oversized_b64() {
    // Broken .gltf JSON rejected.
    let mut bad_gltf = minimal_dir_files();
    bad_gltf.insert("assets/scene.gltf".to_owned(), b"{not json".to_vec());
    assert!(validate_theme_files_detailed(bad_gltf).is_err());

    // HTML/script polyglot disguised as binary rejected, while compact fixture placeholders pass.
    let mut polyglot = minimal_dir_files();
    polyglot.insert(
        "assets/fake.mp3".to_owned(),
        b"  <!doctype html><script>alert(1)</script>".to_vec(),
    );
    assert!(validate_theme_files_detailed(polyglot).is_err());
    assert!(validate_binary_asset_bytes("assets/logo.png", b"png").is_ok());
    assert!(validate_binary_asset_bytes("assets/font.woff2", b"woff2").is_ok());

    // SVG XSS payloads rejected.
    for evil in [
        r#"<svg xmlns="http://www.w3.org/2000/svg"><script>alert(1)</script></svg>"#,
        r#"<svg xmlns="http://www.w3.org/2000/svg"><rect onload="alert(1)"/></svg>"#,
        r#"<svg xmlns="http://www.w3.org/2000/svg"><a href="javascript:alert(1)">x</a></svg>"#,
        r#"<svg xmlns="http://www.w3.org/2000/svg"><foreignObject><div>x</div></foreignObject></svg>"#,
    ] {
        assert!(validate_svg_asset_source(evil).is_err(), "{evil}");
        let mut svg_files = minimal_dir_files();
        svg_files.insert("assets/xss.svg".to_owned(), evil.as_bytes().to_vec());
        assert!(validate_theme_files_detailed(svg_files).is_err(), "{evil}");
    }

    // Case-folding collision caught cleanly.
    let mut collision = minimal_dir_files();
    collision.insert("assets/Hero.png".to_owned(), b"png".to_vec());
    collision.insert("assets/hero.png".to_owned(), b"png".to_vec());
    assert!(validate_theme_files_detailed(collision).is_err());

    // Pre-allocation bounded base64 decode check + valid roundtrip.
    let sixteen_bytes_b64 = "AAAAAAAAAAAAAAAAAAAAAA==";
    let err = decode_base64_bounded(sixteen_bytes_b64, 8).unwrap_err();
    assert!(err.contains("limit"), "{err}");
    let decoded = decode_base64_bounded("SGVsbG8=", 16).expect("valid short base64");
    assert_eq!(decoded, b"Hello");
}
