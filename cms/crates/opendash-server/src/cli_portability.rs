//! Explicitly remote. Old servers must reject this operation rather than fall back to seed.
use serde_json::{Value, json};
use std::ffi::OsString;

pub(super) fn run(args: &[OsString]) -> i32 {
    match request(args) {
        Ok(code) => code,
        Err(msg) => {
            eprintln!("{msg}");
            3
        }
    }
}
fn request(args: &[OsString]) -> Result<i32, String> {
    let mut iter = args.iter().map(|s| s.to_str().unwrap_or(""));
    let op = iter.next().unwrap_or("");
    let slug = iter.next().ok_or("Missing theme ID")?;
    opendash_core::id::validate_package_id(slug)?;
    let mut input = json!({});
    let mut url = std::env::var("OPENDASH_URL").unwrap_or_default();
    let mut token = std::env::var("OPENDASH_TOKEN").unwrap_or_default();
    let mut file = None;
    while let Some(flag) = iter.next() {
        match flag {
            "--revision" if op == "audit" => {
                input["revision_id"] = iter.next().ok_or("Missing revision")?.into()
            }
            "--blueprint" if op == "audit" => {
                file = Some(iter.next().ok_or("Missing Blueprint file")?)
            }
            "--url" => url = iter.next().ok_or("Missing URL")?.into(),
            "--token" => token = iter.next().ok_or("Missing API token")?.into(),
            "--apply" if op == "starter" => input["apply"] = true.into(),
            "--preview-token" if op == "starter" => {
                input["preview_token"] = iter.next().ok_or("Missing preview token")?.into()
            }
            "--json" => {}
            path if op == "starter" && file.is_none() && !path.starts_with('-') => {
                file = Some(path)
            }
            _ => return Err("Unexpected theme argument".into()),
        }
    }
    if url.is_empty() || token.is_empty() {
        return Err("Set OPENDASH_URL and OPENDASH_TOKEN".into());
    }
    if let Some(file) = file {
        let bytes = std::fs::read(file).map_err(|_| "Cannot read Blueprint")?;
        input["blueprint"] =
            serde_json::from_slice::<Value>(&bytes).map_err(|_| "Invalid Blueprint JSON")?;
    } else if op == "starter" {
        return Err("Missing Blueprint file".into());
    }
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|_| "Cannot start HTTP client")?;
    rt.block_on(async move {
        let response = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .map_err(|_| "Cannot start HTTP client")?
            .post(format!(
                "{}/api/v1/themes/{slug}/{op}",
                url.trim_end_matches('/')
            ))
            .bearer_auth(token)
            .json(&input)
            .send()
            .await
            .map_err(|_| "Cannot reach site")?;
        let ok = response.status().is_success();
        let body = response
            .json::<Value>()
            .await
            .map_err(|_| "Invalid server response")?;
        println!("{body}");
        Ok(if !ok {
            3
        } else if op == "audit" {
            match body["status"].as_str() {
                Some("pass") => 0,
                Some("fail") => 1,
                Some("review") => 2,
                _ => 3,
            }
        } else {
            0
        })
    })
}
