//! Package 2 clean root routes, HTTP verbs, cookies, redirects, binary, crypto & mail tests.

#[path = "../support/seo_authoring_harness.rs"]
mod support;

use reqwest::{Client, Method, StatusCode, header, redirect::Policy};
use serde_json::{Value, json};
use support::Site;

async fn setup_folder_plugin(site: &Site, slug: &str, name: &str, files: &[(&str, String)]) {
    let created = site
        .api(
            Method::POST,
            "/api/admin/plugins/create",
            None,
            Some(json!({ "slug": slug, "name": name })),
        )
        .await;
    assert_eq!(created.status(), StatusCode::CREATED);
    let batch_ops: Vec<Value> = files
        .iter()
        .map(|(path, content)| json!({ "path": path, "content": content }))
        .collect();
    let res = site
        .api(
            Method::POST,
            &format!("/api/admin/plugins/{slug}/files/batch"),
            None,
            Some(json!({ "files": batch_ops })),
        )
        .await;
    let st = res.status();
    let txt = res.text().await.unwrap();
    assert_eq!(st, StatusCode::OK, "setup {slug} failed: {txt}");
}

#[tokio::test]
async fn p2_root_routes_verbs_cookies_redirects_binary_crypto_mail_and_security() {
    let site = Site::start().await;
    let no_redir = Client::builder().redirect(Policy::none()).build().unwrap();

    let png_b64 = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mP8/x8AAwMCAO7Z0nQAAAAASUVORK5CYII=";
    let manifest = json!({
        "id": "web-ops",
        "version": "1.0.0",
        "api_version": 1,
        "manifest_schema": 4,
        "min_host_version": opendash_core::plugin::CURRENT_HOST_VERSION,
        "name": "Web Ops",
        "entrypoint": "plugin.js",
        "routes": [
            { "id": "get-items", "method": "GET", "path": "/ops/items", "access": "public", "mount": "root" },
            { "id": "post-item", "method": "POST", "path": "/ops/items", "access": "public", "mount": "root" },
            { "id": "put-item", "method": "PUT", "path": "/ops/items/:id", "access": "public", "mount": "root" },
            { "id": "patch-item", "method": "PATCH", "path": "/ops/items/:id", "access": "public", "mount": "root" },
            { "id": "del-item", "method": "DELETE", "path": "/ops/items/:id", "access": "public", "mount": "root" },
            { "id": "go", "method": "GET", "path": "/ops/go", "access": "public", "mount": "root" },
            { "id": "png", "method": "GET", "path": "/ops/png", "access": "public", "mount": "root" },
            { "id": "svg-bad", "method": "GET", "path": "/ops/svg", "access": "public", "mount": "root" },
            { "id": "bad-cookie", "method": "GET", "path": "/ops/bad-cookie", "access": "public", "mount": "root" },
            { "id": "webhook", "method": "POST", "path": "/ops/webhook", "access": "webhook", "mount": "root" },
            { "id": "crypto-op", "method": "POST", "path": "/ops/crypto", "access": "public", "mount": "root" },
            { "id": "mail-denied", "method": "POST", "path": "/ops/mail-denied", "access": "public", "mount": "root" },
            { "id": "mail-in-get", "method": "GET", "path": "/ops/mail-get", "access": "public", "mount": "root" }
        ]
    });
    let plugin_js = format!(
        r#"
        od.addRoute("get-items", (env) => ({{
            headers: {{ "X-Custom-Shop": "opendash-p2" }},
            cookies: [{{ name: "shop_cart", value: "cart42", path: "/", httpOnly: true, sameSite: "Lax" }}],
            json: {{
                verb: env.payload.method,
                cookies: env.payload.cookies || {{}},
                headers: env.payload.headers || {{}}
            }}
        }}));
        od.addRoute("post-item", (env) => ({{ status: 201, json: {{ verb: env.payload.method, body: env.payload.body }} }}));
        od.addRoute("put-item", (env) => ({{ json: {{ verb: env.payload.method, id: env.payload.params.id }} }}));
        od.addRoute("patch-item", (env) => ({{ json: {{ verb: env.payload.method, id: env.payload.params.id }} }}));
        od.addRoute("del-item", (env) => ({{ json: {{ verb: env.payload.method, id: env.payload.params.id }} }}));
        od.addRoute("go", () => ({{ status: 302, redirect: "/ops/landed" }}));
        od.addRoute("png", () => ({{ content_type: "image/png", body_base64: "{png_b64}" }}));
        od.addRoute("svg-bad", () => ({{ content_type: "image/svg+xml", body_base64: "PHN2Zz48L3N2Zz4=" }}));
        od.addRoute("bad-cookie", () => ({{ cookies: [{{ name: "opendash_session", value: "hijack" }}], json: {{ ok: true }} }}));
        od.addRoute("webhook", (env) => ({{
            json: {{
                raw_body: env.payload.raw_body,
                cookies: env.payload.cookies || {{}},
                headers: env.payload.headers || {{}},
                sigs: env.payload.signature_headers || {{}}
            }}
        }}));
        od.addRoute("crypto-op", (env) => {{
            const req = env.payload || {{}};
            const payload = (req.body && req.body.text) || "opendash";
            const shaHex = od.crypto.sha256(payload);
            const shaB64 = od.crypto.sha256(payload, "base64");
            const mac = od.crypto.hmacSha256("secret-k", payload);
            const rnd = od.crypto.randomBytes(16, "hex");
            const eq = od.crypto.timingSafeEqual(mac, mac);
            const neq = od.crypto.timingSafeEqual(mac, "0".repeat(mac.length));
            const hash = od.crypto.hashPassword("pass-1234!");
            const okPw = od.crypto.verifyPassword("pass-1234!", hash);
            const badPw = od.crypto.verifyPassword("wrong", hash);
            return {{ json: {{ shaHex, shaB64, mac, rnd_len: rnd.length, eq, neq, hash_prefix: hash.slice(0, 8), okPw, badPw }} }};
        }});
        od.addRoute("mail-denied", () => {{
            od.mail.send({{ to: "buyer@example.test", subject: "Hi", text: "Body" }});
            return {{ json: {{ sent: true }} }};
        }});
        od.addRoute("mail-in-get", () => {{
            od.mail.send({{ to: "buyer@example.test", subject: "Hi", text: "Body" }});
            return {{ json: {{ sent: true }} }};
        }});
    "#
    );

    setup_folder_plugin(
        &site,
        "web-ops",
        "Web Ops",
        &[
            ("manifest.json", manifest.to_string()),
            ("plugin.js", plugin_js),
        ],
    )
    .await;
    site.json(
        Method::POST,
        "/api/admin/plugins/web-ops/enable",
        None,
        None,
    )
    .await;

    // GET + Set-Cookie + custom headers + CMS auth/cookie stripping on Public route
    let get_resp = no_redir
        .get(format!("{}/ops/items", site.base))
        .header(header::COOKIE, format!("{}; visitor=v99", site.cookie))
        .header(header::AUTHORIZATION, "Bearer od_pat_should_be_stripped")
        .send()
        .await
        .unwrap();
    assert_eq!(get_resp.status(), StatusCode::OK);
    assert_eq!(
        get_resp.headers().get("x-custom-shop").unwrap(),
        "opendash-p2"
    );
    let set_cookie = get_resp
        .headers()
        .get(header::SET_COOKIE)
        .unwrap()
        .to_str()
        .unwrap()
        .to_owned();
    assert!(
        set_cookie.contains("shop_cart=cart42"),
        "Set-Cookie: {set_cookie}"
    );
    let get_json: Value = get_resp.json().await.unwrap();
    assert_eq!(get_json["verb"], "GET");
    assert_eq!(get_json["cookies"]["visitor"], "v99");
    assert!(get_json["cookies"].get("opendash_session").is_none());
    assert!(get_json["headers"].get("authorization").is_none());

    // POST / PUT / PATCH / DELETE on clean root routes
    let post_r = no_redir
        .post(format!("{}/ops/items", site.base))
        .header("Origin", &site.base)
        .json(&json!({ "sku": "X" }))
        .send()
        .await
        .unwrap();
    assert_eq!(post_r.status(), StatusCode::CREATED);
    assert_eq!(post_r.json::<Value>().await.unwrap()["verb"], "POST");

    for (method, expected_verb) in [
        (Method::PUT, "PUT"),
        (Method::PATCH, "PATCH"),
        (Method::DELETE, "DELETE"),
    ] {
        let r = no_redir
            .request(method, format!("{}/ops/items/item-7", site.base))
            .header("Origin", &site.base)
            .send()
            .await
            .unwrap();
        assert_eq!(r.status(), StatusCode::OK);
        let j: Value = r.json().await.unwrap();
        assert_eq!(j["verb"], expected_verb);
        assert_eq!(j["id"], "item-7");
    }

    // 302 Redirect
    let go = no_redir
        .get(format!("{}/ops/go", site.base))
        .send()
        .await
        .unwrap();
    assert_eq!(go.status(), StatusCode::FOUND);
    assert_eq!(go.headers().get(header::LOCATION).unwrap(), "/ops/landed");

    // Binary PNG allowed, image/svg+xml & core session Set-Cookie blocked
    let png = no_redir
        .get(format!("{}/ops/png", site.base))
        .send()
        .await
        .unwrap();
    assert_eq!(png.status(), StatusCode::OK);
    assert_eq!(
        png.headers().get(header::CONTENT_TYPE).unwrap(),
        "image/png"
    );
    assert!(png.bytes().await.unwrap().starts_with(b"\x89PNG"));

    let svg = no_redir
        .get(format!("{}/ops/svg", site.base))
        .send()
        .await
        .unwrap();
    assert_eq!(svg.status(), StatusCode::BAD_GATEWAY);
    let bad_c = no_redir
        .get(format!("{}/ops/bad-cookie", site.base))
        .send()
        .await
        .unwrap();
    assert_eq!(bad_c.status(), StatusCode::BAD_GATEWAY);

    // Webhook strips CMS session cookies & Authorization, passes raw_body + signature headers
    let wh = no_redir
        .post(format!("{}/ops/webhook", site.base))
        .header(header::COOKIE, format!("{}; shop=ok", site.cookie))
        .header(header::AUTHORIZATION, "Bearer secret")
        .header("Stripe-Signature", "t=1,v1=abc")
        .body("{\"event\":\"paid\"}")
        .send()
        .await
        .unwrap();
    assert_eq!(wh.status(), StatusCode::OK);
    let wh_j: Value = wh.json().await.unwrap();
    assert_eq!(wh_j["raw_body"], "{\"event\":\"paid\"}");
    assert!(wh_j["cookies"].get("opendash_session").is_none());
    assert!(wh_j["headers"].get("authorization").is_none());
    assert_eq!(wh_j["sigs"]["stripe-signature"], "t=1,v1=abc");

    // od.crypto.* end-to-end
    let cr = no_redir
        .post(format!("{}/ops/crypto", site.base))
        .header("Origin", &site.base)
        .json(&json!({ "text": "opendash-crypto" }))
        .send()
        .await
        .unwrap();
    assert_eq!(cr.status(), StatusCode::OK);
    let cr_j: Value = cr.json().await.unwrap();
    assert_eq!(cr_j["shaHex"].as_str().unwrap().len(), 64);
    assert!(cr_j["shaB64"].as_str().unwrap().ends_with('='));
    assert_eq!(cr_j["rnd_len"], 32);
    assert_eq!(cr_j["eq"], true);
    assert_eq!(cr_j["neq"], false);
    assert!(cr_j["hash_prefix"].as_str().unwrap().starts_with("$argon2"));
    assert_eq!(cr_j["okPw"], true);
    assert_eq!(cr_j["badPw"], false);

    // od.mail.send permission denial and RouteGet mode rejection
    let md = no_redir
        .post(format!("{}/ops/mail-denied", site.base))
        .header("Origin", &site.base)
        .send()
        .await
        .unwrap();
    assert!(!md.status().is_success());
    let mg = no_redir
        .get(format!("{}/ops/mail-get", site.base))
        .send()
        .await
        .unwrap();
    assert!(!mg.status().is_success());

    // Reserved root '/' & '/admin' rejected by plugin editor manifest validator
    for reserved in ["/", "/admin"] {
        let mut bad_m = manifest.clone();
        bad_m["routes"] = json!([{
            "id": "hijack",
            "method": "GET",
            "path": reserved,
            "access": "public",
            "mount": "root"
        }]);
        let res = site
            .api(
                Method::PUT,
                "/api/admin/plugins/web-ops/files/manifest.json",
                None,
                Some(json!({ "content": bad_m.to_string() })),
            )
            .await;
        assert!(
            !res.status().is_success(),
            "reserved root {reserved} was allowed"
        );
    }
}
