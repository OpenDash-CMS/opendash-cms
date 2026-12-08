#[path = "../support/auth_security_harness.rs"]
mod harness;

use std::{
    fs,
    time::{SystemTime, UNIX_EPOCH},
};

use harness::*;
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

#[tokio::test]
async fn user_email_crud_and_active_sessions_reset_credential_revocation() {
    let tmp = TempDirGuard::new("sessions");
    let root = tmp.path().join("site");
    let db_path = root.join("database/opendash.sqlite");
    fs::create_dir_all(db_path.parent().unwrap()).unwrap();
    let srv = spawn_server(&root, &db_path).await;
    let client = http_client();

    let (sc, _, _) = req_json(
        &client,
        Method::POST,
        &format!("{}/auth/setup", srv.base_url),
        None,
        None,
        None,
        &[],
        Some(json!({ "username": "admin", "password": "AdminPassword123!", "email": "Admin@Example.com" })),
    )
    .await;
    assert_eq!(sc, StatusCode::CREATED);
    let (cookie_a, csrf_a, _) = login_ua(
        &client,
        &srv.base_url,
        "admin",
        "AdminPassword123!",
        "Chrome/120 TestBrowser",
    )
    .await;

    let (_, _, prof) = req_json(
        &client,
        Method::GET,
        &format!("{}/api/admin/profile", srv.base_url),
        Some(&cookie_a),
        None,
        None,
        &[],
        None,
    )
    .await;
    assert_eq!(prof["email"], "admin@example.com");

    let (ec, _, ed_val) = req_json(
        &client,
        Method::POST,
        &format!("{}/api/admin/users", srv.base_url),
        Some(&cookie_a),
        Some(&csrf_a),
        None,
        &[],
        Some(json!({ "username": "editor1", "password": "EditorPassword123!", "role": "editor", "email": "ed1@example.com" })),
    )
    .await;
    assert_eq!(ec, StatusCode::CREATED);
    let ed_id = ed_val["id"].as_i64().unwrap();
    let ed_ver = ed_val["version"].as_i64().unwrap();

    let (dup_status, _, dup_val) = req_json(
        &client,
        Method::POST,
        &format!("{}/api/admin/users", srv.base_url),
        Some(&cookie_a),
        Some(&csrf_a),
        None,
        &[],
        Some(json!({ "username": "editor2", "password": "EditorPassword123!", "role": "editor", "email": "ED1@EXAMPLE.COM" })),
    )
    .await;
    assert_eq!(dup_status, StatusCode::CONFLICT);
    assert!(
        dup_val["raw"]
            .as_str()
            .unwrap_or("")
            .contains("email_already_in_use")
    );

    let (ps, _, pval) = req_json(
        &client,
        Method::PATCH,
        &format!("{}/api/admin/users/{ed_id}", srv.base_url),
        Some(&cookie_a),
        Some(&csrf_a),
        Some(&format!("\"v{ed_ver}\"")),
        &[],
        Some(json!({ "email": "ed1-updated@example.com" })),
    )
    .await;
    assert_eq!(ps, StatusCode::OK);
    assert_eq!(pval["email"], "ed1-updated@example.com");

    let (_, _, qres) = req_json(
        &client,
        Method::GET,
        &format!("{}/api/admin/users?q=ed1-updated", srv.base_url),
        Some(&cookie_a),
        None,
        None,
        &[],
        None,
    )
    .await;
    assert_eq!(qres["total"], 1);
    assert_eq!(qres["items"][0]["username"], "editor1");

    let pv1 = prof["version"].as_i64().unwrap();
    let (no_pw_status, _, no_pw_val) = req_json(
        &client,
        Method::PUT,
        &format!("{}/api/admin/profile", srv.base_url),
        Some(&cookie_a),
        Some(&csrf_a),
        Some(&format!("\"v{pv1}\"")),
        &[],
        Some(json!({ "email": "newadmin@example.com" })),
    )
    .await;
    assert_eq!(no_pw_status, StatusCode::FORBIDDEN);
    assert!(
        no_pw_val["raw"]
            .as_str()
            .unwrap_or("")
            .contains("invalid_current_password")
    );

    let (ok_pw_status, _, prof2) = req_json(
        &client,
        Method::PUT,
        &format!("{}/api/admin/profile", srv.base_url),
        Some(&cookie_a),
        Some(&csrf_a),
        Some(&format!("\"v{pv1}\"")),
        &[],
        Some(json!({ "email": "newadmin@example.com", "current_password": "AdminPassword123!" })),
    )
    .await;
    assert_eq!(ok_pw_status, StatusCode::OK);
    assert_eq!(prof2["email"], "newadmin@example.com");
    let pv2 = prof2["version"].as_i64().unwrap();

    let (cookie_b, _, _) = login_ua(
        &client,
        &srv.base_url,
        "admin",
        "AdminPassword123!",
        "Firefox/121 OtherDevice",
    )
    .await;
    let (cookie_ed, _, _) = login_ua(
        &client,
        &srv.base_url,
        "editor1",
        "EditorPassword123!",
        "Safari/17 Editor",
    )
    .await;

    let (ls, _, list) = req_json(
        &client,
        Method::GET,
        &format!("{}/api/admin/profile/sessions", srv.base_url),
        Some(&cookie_a),
        None,
        None,
        &[],
        None,
    )
    .await;
    assert_eq!(ls, StatusCode::OK);
    let items = list["items"].as_array().unwrap();
    assert_eq!(items.len(), 2);
    let b_id = items
        .iter()
        .find(|s| !s["is_current"].as_bool().unwrap())
        .unwrap()["session_id"]
        .as_str()
        .unwrap()
        .to_string();

    let (_, _, ed_sess_list) = req_json(
        &client,
        Method::GET,
        &format!("{}/api/admin/users/{ed_id}/sessions", srv.base_url),
        Some(&cookie_a),
        None,
        None,
        &[],
        None,
    )
    .await;
    let ed_sid = ed_sess_list["items"][0]["session_id"]
        .as_str()
        .unwrap()
        .to_string();
    assert_eq!(
        req_json(
            &client,
            Method::DELETE,
            &format!("{}/api/admin/profile/sessions/{ed_sid}", srv.base_url),
            Some(&cookie_a),
            Some(&csrf_a),
            None,
            &[],
            None,
        )
        .await
        .0,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        req_json(
            &client,
            Method::DELETE,
            &format!("{}/api/admin/profile/sessions/{b_id}", srv.base_url),
            Some(&cookie_a),
            Some(&csrf_a),
            None,
            &[],
            None,
        )
        .await
        .0,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        req_json(
            &client,
            Method::GET,
            &format!("{}/auth/me", srv.base_url),
            Some(&cookie_b),
            None,
            None,
            &[],
            None,
        )
        .await
        .0,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        req_json(
            &client,
            Method::GET,
            &format!("{}/auth/me", srv.base_url),
            Some(&cookie_a),
            None,
            None,
            &[],
            None,
        )
        .await
        .0,
        StatusCode::OK
    );

    let (cookie_c, _, _) = login_ua(
        &client,
        &srv.base_url,
        "admin",
        "AdminPassword123!",
        "Edge/120",
    )
    .await;
    let (_, _, pat1) = req_json(
        &client,
        Method::POST,
        &format!("{}/api/admin/tokens", srv.base_url),
        Some(&cookie_a),
        Some(&csrf_a),
        None,
        &[],
        Some(json!({ "name": "pat1", "scopes": ["site:read"] })),
    )
    .await;
    let pat1_tok = pat1["token"].as_str().unwrap().to_string();
    let (ro_s, _, ro_v) = req_json(
        &client,
        Method::POST,
        &format!("{}/api/admin/profile/sessions/revoke-others", srv.base_url),
        Some(&cookie_a),
        Some(&csrf_a),
        None,
        &[],
        None,
    )
    .await;
    assert_eq!(ro_s, StatusCode::OK);
    assert_eq!(ro_v["revoked_count"], 1);
    assert_eq!(
        req_json(
            &client,
            Method::GET,
            &format!("{}/auth/me", srv.base_url),
            Some(&cookie_c),
            None,
            None,
            &[],
            None,
        )
        .await
        .0,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        client
            .get(format!("{}/api/v1/site/overview", srv.base_url))
            .bearer_auth(&pat1_tok)
            .send()
            .await
            .unwrap()
            .status(),
        StatusCode::OK
    );
    assert_eq!(
        req_json(
            &client,
            Method::PUT,
            &format!("{}/api/admin/profile", srv.base_url),
            Some(&cookie_a),
            Some(&csrf_a),
            Some(&format!("\"v{pv2}\"")),
            &[],
            Some(json!({
                "current_password": "AdminPassword123!",
                "new_password": "AdminPasswordChanged789!"
            })),
        )
        .await
        .0,
        StatusCode::OK
    );
    assert_eq!(
        req_json(
            &client,
            Method::GET,
            &format!("{}/auth/me", srv.base_url),
            Some(&cookie_a),
            None,
            None,
            &[],
            None,
        )
        .await
        .0,
        StatusCode::OK
    );
    assert_eq!(
        client
            .get(format!("{}/api/v1/site/overview", srv.base_url))
            .bearer_auth(&pat1_tok)
            .send()
            .await
            .unwrap()
            .status(),
        StatusCode::UNAUTHORIZED
    );

    assert_eq!(
        req_json(
            &client,
            Method::POST,
            &format!(
                "{}/api/admin/users/{ed_id}/sessions/revoke-all",
                srv.base_url
            ),
            Some(&cookie_a),
            Some(&csrf_a),
            None,
            &[],
            None,
        )
        .await
        .0,
        StatusCode::OK
    );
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

    let (_, _, pat2) = req_json(
        &client,
        Method::POST,
        &format!("{}/api/admin/tokens", srv.base_url),
        Some(&cookie_a),
        Some(&csrf_a),
        None,
        &[],
        Some(json!({ "name": "pat2", "scopes": ["site:read"] })),
    )
    .await;
    let pat2_tok = pat2["token"].as_str().unwrap().to_string();
    let (_, _, dcr) = req_json(
        &client,
        Method::POST,
        &format!("{}/oauth/register", srv.base_url),
        None,
        None,
        None,
        &[],
        Some(json!({
            "client_name": "ResetClient",
            "redirect_uris": ["http://127.0.0.1:19999/cb"],
            "token_endpoint_auth_method": "none",
            "scope": "site:read mcp:access"
        })),
    )
    .await;
    let cid = dcr["client_id"].as_str().unwrap().to_string();
    let verifier = "pkce_verifier_secret_0123456789_abcdefghijklmnopqrstuvwxyz";
    let challenge = b64url(&Sha256::digest(verifier.as_bytes()));
    let (_, _, dec) = req_json(
        &client,
        Method::POST,
        &format!("{}/api/admin/oauth/authorize/decision", srv.base_url),
        Some(&cookie_a),
        Some(&csrf_a),
        None,
        &[],
        Some(json!({
            "client_id": cid,
            "redirect_uri": "http://127.0.0.1:19999/cb",
            "code_challenge": challenge,
            "scopes": ["site:read", "mcp:access"],
            "state": "s",
            "resource": null,
            "approve": true
        })),
    )
    .await;
    let code = url::Url::parse(dec["redirect_to"].as_str().unwrap())
        .unwrap()
        .query_pairs()
        .find(|(k, _)| k == "code")
        .unwrap()
        .1
        .into_owned();
    let tok_res: Value = client
        .post(format!("{}/oauth/token", srv.base_url))
        .form(&[
            ("grant_type", "authorization_code"),
            ("code", code.as_str()),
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
    let oat = tok_res["access_token"].as_str().unwrap().to_string();
    let ort = tok_res["refresh_token"].as_str().unwrap().to_string();

    let raw_reset = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
    let pool = sqlx::sqlite::SqlitePoolOptions::new()
        .connect_with(sqlx::sqlite::SqliteConnectOptions::new().filename(&srv.db_path))
        .await
        .unwrap();
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs() as i64;
    sqlx::query(
        "INSERT INTO password_reset_tokens (user_id, token_hash, expires_at, created_at) VALUES (1, ?, ?, ?)",
    )
    .bind(sha256_hex(raw_reset))
    .bind(now + 600)
    .bind(now)
    .execute(&pool)
    .await
    .unwrap();
    pool.close().await;

    assert_eq!(
        req_json(
            &client,
            Method::POST,
            &format!("{}/auth/password-reset/confirm", srv.base_url),
            None,
            None,
            None,
            &[],
            Some(json!({ "token": raw_reset, "new_password": "AdminPasswordReset456!" })),
        )
        .await
        .0,
        StatusCode::OK
    );
    assert_eq!(
        req_json(
            &client,
            Method::GET,
            &format!("{}/auth/me", srv.base_url),
            Some(&cookie_a),
            None,
            None,
            &[],
            None
        )
        .await
        .0,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        client
            .get(format!("{}/api/v1/site/overview", srv.base_url))
            .bearer_auth(&pat2_tok)
            .send()
            .await
            .unwrap()
            .status(),
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        client
            .post(format!("{}/mcp", srv.base_url))
            .bearer_auth(&oat)
            .json(&json!({"jsonrpc":"2.0","id":1,"method":"ping"}))
            .send()
            .await
            .unwrap()
            .status(),
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        client
            .post(format!("{}/oauth/token", srv.base_url))
            .form(&[
                ("grant_type", "refresh_token"),
                ("refresh_token", ort.as_str()),
                ("client_id", cid.as_str())
            ])
            .send()
            .await
            .unwrap()
            .status(),
        StatusCode::BAD_REQUEST
    );
    let _ = login_ua(
        &client,
        &srv.base_url,
        "admin",
        "AdminPasswordReset456!",
        "Chrome/121",
    )
    .await;
}
