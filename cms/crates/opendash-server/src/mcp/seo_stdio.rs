//! Stdio SEO always forwards to the authenticated live server, never local DB.
use super::seo_tools;
use crate::error::ApiError;
use serde_json::{Value, json};
pub fn call(name: &str, args: &Value) -> Value {
    if let Err(e) = seo_tools::validate_args(name, args) {
        return seo_tools::error(e);
    }
    let base = std::env::var("OPENDASH_URL").unwrap_or_else(|_| "http://127.0.0.1:3000".into());
    let token = match std::env::var("OPENDASH_TOKEN") {
        Ok(token) if !token.trim().is_empty() => token,
        _ => return seo_tools::error(ApiError::unauthorized("OPENDASH_TOKEN is required.")),
    };
    let runtime = match tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    {
        Ok(rt) => rt,
        Err(_) => return seo_tools::error(ApiError::internal("Cannot start HTTP runtime.")),
    };
    runtime.block_on(async {
        let result: Result<Value, ApiError> = async {
            let client = reqwest::Client::builder()
                .timeout(std::time::Duration::from_secs(15))
                .redirect(reqwest::redirect::Policy::none())
                .build()
                .map_err(|_| ApiError::internal("Cannot create HTTP client."))?;
            let base = base.trim_end_matches('/');
            let mut body = args.clone();
            let request = if name == "explain_sitemap_url" && args.get("url").is_some() {
                if args.get("content_type").is_some() || args.get("id").is_some() {
                    return Err(ApiError::bad_request("Choose entry identity or URL."));
                }
                client
                    .post(format!("{base}/api/v1/seo/explain-url"))
                    .json(&json!({"url":args["url"]}))
            } else if name == "update_home_seo" {
                let version = args["version"]
                    .as_i64()
                    .ok_or_else(|| ApiError::bad_request("version is required."))?;
                body.as_object_mut().unwrap().remove("version");
                client
                    .patch(format!("{base}/api/v1/seo/home"))
                    .header("If-Match", format!("\"v{version}\""))
                    .json(&body)
            } else {
                let (key, id) = seo_tools::identity(args)?;
                let path = format!("{base}/api/v1/seo/entries/{key}/{id}");
                match name {
                    "get_seo_context" | "explain_sitemap_url" => {
                        client.get(format!("{path}/context"))
                    }
                    "analyze_seo" => client.post(format!("{path}/analyze")).json(&json!({})),
                    "propose_seo_changes" => {
                        body.as_object_mut().unwrap().remove("content_type");
                        body.as_object_mut().unwrap().remove("id");
                        client.post(format!("{path}/proposals")).json(&body)
                    }
                    "update_seo" => {
                        let version = args["version"]
                            .as_i64()
                            .ok_or_else(|| ApiError::bad_request("version is required."))?;
                        for key in ["content_type", "id", "version"] {
                            body.as_object_mut().unwrap().remove(key);
                        }
                        client
                            .patch(format!("{base}/api/v1/entries/{key}/{id}/seo"))
                            .header("If-Match", format!("\"v{version}\""))
                            .json(&body)
                    }
                    _ => return Err(ApiError::bad_request("Unknown SEO tool.")),
                }
            };
            let response = request
                .bearer_auth(token.trim())
                .send()
                .await
                .map_err(|_| ApiError::service_unavailable("Live server request failed."))?;
            let status = response.status();
            let text = response
                .text()
                .await
                .map_err(|_| ApiError::service_unavailable("Cannot read live server response."))?;
            let value: Value =
                serde_json::from_str(&text).unwrap_or_else(|_| json!({"message":text}));
            if !status.is_success() {
                let error = value.get("error").unwrap_or(&value);
                let message = error
                    .get("message")
                    .and_then(Value::as_str)
                    .unwrap_or(&text);
                return Err(ApiError(status, message.to_owned().into()));
            }
            let value = if name == "explain_sitemap_url" && args.get("url").is_none() {
                json!({"route":value["route"],"context_digest":value["context_digest"]})
            } else {
                value
            };
            Ok(json!({"isError":false,"content":[{"type":"text","text":value.to_string()}]}))
        }
        .await;
        result.unwrap_or_else(seo_tools::error)
    })
}
