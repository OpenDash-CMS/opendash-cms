#[path = "../support/auth_security_harness.rs"]
mod harness;

use std::fs;

use harness::*;
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

#[tokio::test]
async fn totp_setup_anti_replay_recovery_policy_gate_and_admin_reset() {
    let tmp = TempDirGuard::new("totp-policy");
    let root = tmp.path().join("site");
    let db_path = root.join("database/opendash.sqlite");
    fs::create_dir_all(db_path.parent().unwrap()).unwrap();
    let srv = spawn_server(&root, &db_path).await;
    let client = http_client();

    assert_eq!(
        req_json(
            &client,
            Method::POST,
            &format!("{}/auth/setup", srv.base_url),
            None,
            None,
            None,
            &[],
            Some(json!({ "username": "admin", "password": "AdminPassword123!" })),
        )
        .await
        .0,
        StatusCode::CREATED
    );
    let (cookie1, mut csrf1, lv1) = login_ua(
        &client,
        &srv.base_url,
        "admin",
        "AdminPassword123!",
        "Chrome",
    )
    .await;
    let admin1_id = lv1["user"]["id"].as_i64().unwrap();

    let (_, _, ed_created) = req_json(
        &client,
        Method::POST,
        &format!("{}/api/admin/users", srv.base_url),
        Some(&cookie1),
        Some(&csrf1),
        None,
        &[],
        Some(json!({ "username": "editor", "password": "EditorPassword123!", "role": "editor" })),
    )
    .await;
    let ed_id = ed_created["id"].as_i64().unwrap();
    assert_eq!(
        req_json(
            &client,
            Method::POST,
            &format!("{}/api/admin/users", srv.base_url),
            Some(&cookie1),
            Some(&csrf1),
            None,
            &[],
            Some(
                json!({ "username": "admin2", "password": "Admin2Password123!", "role": "admin" })
            ),
        )
        .await
        .0,
        StatusCode::CREATED
    );

    let (cookie_a2, csrf_a2, _) = login_ua(
        &client,
        &srv.base_url,
        "admin2",
        "Admin2Password123!",
        "Chrome",
    )
    .await;
    let (_, _, pat_a2) = req_json(
        &client,
        Method::POST,
        &format!("{}/api/admin/tokens", srv.base_url),
        Some(&cookie_a2),
        Some(&csrf_a2),
        None,
        &[],
        Some(json!({ "name": "a2", "scopes": ["site:read"] })),
    )
    .await;
    let pat_a2_tok = pat_a2["token"].as_str().unwrap().to_string();

    let (_, _, dcr) = req_json(
        &client,
        Method::POST,
        &format!("{}/oauth/register", srv.base_url),
        None,
        None,
        None,
        &[],
        Some(json!({
            "client_name": "GatedOAuth",
            "redirect_uris": ["http://127.0.0.1:19999/cb"],
            "token_endpoint_auth_method": "none",
            "scope": "site:read mcp:access"
        })),
    )
    .await;
    let cid = dcr["client_id"].as_str().unwrap().to_string();
    let verifier = "pkce_verifier_gate_test_0123456789_abcdefghijklmnopqrstuvwxyz";
    let (_, _, dec) = req_json(
        &client,
        Method::POST,
        &format!("{}/api/admin/oauth/authorize/decision", srv.base_url),
        Some(&cookie_a2),
        Some(&csrf_a2),
        None,
        &[],
        Some(json!({
            "client_id": cid,
            "redirect_uri": "http://127.0.0.1:19999/cb",
            "code_challenge": b64url(&Sha256::digest(verifier.as_bytes())),
            "scopes": ["site:read", "mcp:access"],
            "state": "s",
            "resource": null,
            "approve": true
        })),
    )
    .await;
    let ocode = url::Url::parse(dec["redirect_to"].as_str().unwrap())
        .unwrap()
        .query_pairs()
        .find(|(k, _)| k == "code")
        .unwrap()
        .1
        .into_owned();
    let otok: Value = client
        .post(format!("{}/oauth/token", srv.base_url))
        .form(&[
            ("grant_type", "authorization_code"),
            ("code", ocode.as_str()),
            ("redirect_uri", "http://127.0.0.1:19999/cb"),
            ("client_id", cid.as_str()),
            ("code_verifier", verifier),
        ])
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let oat_a2 = otok["access_token"].as_str().unwrap().to_string();
    let ort_a2 = otok["refresh_token"].as_str().unwrap().to_string();

    // Safe Lockout Guard before 2FA is enabled
    let (_, _, pol0) = req_json(
        &client,
        Method::GET,
        &format!("{}/api/admin/settings/auth-security", srv.base_url),
        Some(&cookie1),
        None,
        None,
        &[],
        None,
    )
    .await;
    let pol_ver = pol0["version"].as_i64().unwrap();
    let (guard_s, _, guard_v) = req_json(
        &client,
        Method::PUT,
        &format!("{}/api/admin/settings/auth-security", srv.base_url),
        Some(&cookie1),
        Some(&csrf1),
        Some(&format!("\"v{pol_ver}\"")),
        &[],
        Some(json!({ "two_factor_policy": "require_admin" })),
    )
    .await;
    assert_eq!(guard_s, StatusCode::CONFLICT);
    assert!(
        guard_v["raw"]
            .as_str()
            .unwrap_or("")
            .contains("admin_2fa_required_before_policy")
    );

    // Admin enables TOTP -> same-step replay blocked -> 5-attempt challenge lock -> recovery code login
    let (s_setup, _, setup_v) = req_json(
        &client,
        Method::POST,
        &format!("{}/api/admin/profile/2fa/setup", srv.base_url),
        Some(&cookie1),
        Some(&csrf1),
        None,
        &[],
        Some(json!({ "current_password": "AdminPassword123!" })),
    )
    .await;
    assert_eq!(s_setup, StatusCode::OK);
    let sec_b32 = setup_v["secret_base32"].as_str().unwrap().to_string();
    assert!(setup_v["qr_svg"].as_str().unwrap().contains("<svg"));
    assert!(
        setup_v["otpauth_uri"]
            .as_str()
            .unwrap()
            .starts_with("otpauth://totp/")
    );

    let code_t = totp_now(&sec_b32);
    let (s_conf, _, conf_v) = req_json(
        &client,
        Method::POST,
        &format!("{}/api/admin/profile/2fa/confirm", srv.base_url),
        Some(&cookie1),
        Some(&csrf1),
        None,
        &[],
        Some(json!({ "code": code_t })),
    )
    .await;
    assert_eq!(s_conf, StatusCode::OK);
    let rec_codes: Vec<String> = conf_v["recovery_codes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap().to_string())
        .collect();
    assert_eq!(rec_codes.len(), 10);

    assert_eq!(
        req_json(
            &client,
            Method::POST,
            &format!(
                "{}/api/admin/profile/2fa/recovery-codes/regenerate",
                srv.base_url
            ),
            Some(&cookie1),
            Some(&csrf1),
            None,
            &[],
            Some(json!({ "current_password": "AdminPassword123!", "code": code_t })),
        )
        .await
        .0,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        req_json(
            &client,
            Method::POST,
            &format!(
                "{}/api/admin/profile/2fa/recovery-codes/regenerate",
                srv.base_url
            ),
            Some(&cookie1),
            Some(&csrf1),
            None,
            &[],
            Some(json!({ "current_password": "AdminPassword123!", "code": rec_codes[0] })),
        )
        .await
        .0,
        StatusCode::UNAUTHORIZED
    );

    let (_, _, ch_bad) = req_json(
        &client,
        Method::POST,
        &format!("{}/auth/login", srv.base_url),
        None,
        None,
        None,
        &[],
        Some(json!({ "username": "admin", "password": "AdminPassword123!" })),
    )
    .await;
    let ctok_bad = ch_bad["challenge_token"].as_str().unwrap();
    for _ in 0..5 {
        assert_eq!(
            req_json(
                &client,
                Method::POST,
                &format!("{}/auth/login/2fa", srv.base_url),
                None,
                None,
                None,
                &[],
                Some(json!({ "challenge_token": ctok_bad, "code": "000000" })),
            )
            .await
            .0,
            StatusCode::UNAUTHORIZED
        );
    }
    assert_eq!(
        req_json(
            &client,
            Method::POST,
            &format!("{}/auth/login/2fa", srv.base_url),
            None,
            None,
            None,
            &[],
            Some(json!({ "challenge_token": ctok_bad, "code": rec_codes[0] })),
        )
        .await
        .0,
        StatusCode::UNAUTHORIZED
    );

    let (_, _, ch_ok) = req_json(
        &client,
        Method::POST,
        &format!("{}/auth/login", srv.base_url),
        None,
        None,
        None,
        &[],
        Some(json!({ "username": "admin", "password": "AdminPassword123!" })),
    )
    .await;
    let (l2_s, l2_h, l2_v) = req_json(
        &client,
        Method::POST,
        &format!("{}/auth/login/2fa", srv.base_url),
        None,
        None,
        None,
        &[],
        Some(json!({ "challenge_token": ch_ok["challenge_token"], "code": rec_codes[0] })),
    )
    .await;
    assert_eq!(l2_s, StatusCode::OK);
    let cookie1b = cookie_from_headers(&l2_h);
    csrf1 = l2_v["csrf_token"].as_str().unwrap().to_string();

    // Policy require_all enforces mfa_setup_only across Cookie + PAT + OAuth
    let (cookie_ed, csrf_ed, _) = login_ua(
        &client,
        &srv.base_url,
        "editor",
        "EditorPassword123!",
        "Chrome",
    )
    .await;
    assert_eq!(
        req_json(
            &client,
            Method::PUT,
            &format!("{}/api/admin/settings/auth-security", srv.base_url),
            Some(&cookie1b),
            Some(&csrf1),
            Some(&format!("\"v{pol_ver}\"")),
            &[],
            Some(json!({ "two_factor_policy": "require_all" })),
        )
        .await
        .0,
        StatusCode::OK
    );
    assert_eq!(
        req_json(
            &client,
            Method::PUT,
            &format!("{}/api/admin/settings/auth-security", srv.base_url),
            Some(&cookie1b),
            Some(&csrf1),
            Some(&format!("\"v{pol_ver}\"")),
            &[],
            Some(json!({ "two_factor_policy": "optional" })),
        )
        .await
        .0,
        StatusCode::PRECONDITION_FAILED
    );

    let pat_gate = client
        .get(format!("{}/api/v1/site/overview", srv.base_url))
        .bearer_auth(&pat_a2_tok)
        .send()
        .await
        .unwrap();
    assert_eq!(pat_gate.status(), StatusCode::FORBIDDEN);
    assert_eq!(
        pat_gate.json::<Value>().await.unwrap()["error"]["code"],
        "mfa_setup_required"
    );
    assert_eq!(
        client
            .post(format!("{}/mcp", srv.base_url))
            .bearer_auth(&oat_a2)
            .json(&json!({"jsonrpc":"2.0","id":1,"method":"ping"}))
            .send()
            .await
            .unwrap()
            .status(),
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        client
            .post(format!("{}/oauth/token", srv.base_url))
            .form(&[
                ("grant_type", "refresh_token"),
                ("refresh_token", ort_a2.as_str()),
                ("client_id", cid.as_str())
            ])
            .send()
            .await
            .unwrap()
            .status(),
        StatusCode::FORBIDDEN
    );

    let (_, _, ed_me) = req_json(
        &client,
        Method::GET,
        &format!("{}/auth/me", srv.base_url),
        Some(&cookie_ed),
        None,
        None,
        &[],
        None,
    )
    .await;
    assert_eq!(ed_me["totp_setup_required"], true);
    assert_eq!(
        req_json(
            &client,
            Method::PUT,
            &format!("{}/api/admin/profile", srv.base_url),
            Some(&cookie_ed),
            Some(&csrf_ed),
            Some("\"v1\""),
            &[],
            Some(json!({ "username": "editor_blocked" })),
        )
        .await
        .0,
        StatusCode::FORBIDDEN
    );

    let (_, _, ed_setup) = req_json(
        &client,
        Method::POST,
        &format!("{}/api/admin/profile/2fa/setup", srv.base_url),
        Some(&cookie_ed),
        Some(&csrf_ed),
        None,
        &[],
        Some(json!({ "current_password": "EditorPassword123!" })),
    )
    .await;
    let ed_code = totp_now(ed_setup["secret_base32"].as_str().unwrap());
    assert_eq!(
        req_json(
            &client,
            Method::POST,
            &format!("{}/api/admin/profile/2fa/confirm", srv.base_url),
            Some(&cookie_ed),
            Some(&csrf_ed),
            None,
            &[],
            Some(json!({ "code": ed_code })),
        )
        .await
        .0,
        StatusCode::OK
    );
    let (_, _, ed_me2) = req_json(
        &client,
        Method::GET,
        &format!("{}/auth/me", srv.base_url),
        Some(&cookie_ed),
        None,
        None,
        &[],
        None,
    )
    .await;
    assert_eq!(ed_me2["totp_setup_required"], false);
    assert_eq!(
        req_json(
            &client,
            Method::POST,
            &format!("{}/api/admin/profile/2fa/disable", srv.base_url),
            Some(&cookie_ed),
            Some(&csrf_ed),
            None,
            &[],
            Some(json!({ "current_password": "EditorPassword123!", "code": ed_code })),
        )
        .await
        .0,
        StatusCode::CONFLICT
    );

    assert_eq!(
        req_json(
            &client,
            Method::POST,
            &format!("{}/api/admin/users/{admin1_id}/2fa/reset", srv.base_url),
            Some(&cookie1b),
            Some(&csrf1),
            Some("\"v2\""),
            &[],
            Some(json!({ "admin_current_password": "AdminPassword123!" })),
        )
        .await
        .0,
        StatusCode::CONFLICT
    );
    let (ar_s, _, ar_v) = req_json(
        &client,
        Method::POST,
        &format!("{}/api/admin/users/{ed_id}/2fa/reset", srv.base_url),
        Some(&cookie1b),
        Some(&csrf1),
        Some("\"v2\""),
        &[],
        Some(json!({ "admin_current_password": "AdminPassword123!" })),
    )
    .await;
    assert_eq!(ar_s, StatusCode::OK);
    assert_eq!(ar_v["totp_enabled"], false);
    assert_eq!(
        req_json(
            &client,
            Method::GET,
            &format!("{}/auth/me", srv.base_url),
            Some(&cookie_ed),
            None,
            None,
            &[],
            None,
        )
        .await
        .0,
        StatusCode::UNAUTHORIZED
    );
}
