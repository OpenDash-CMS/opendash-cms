use std::{
    fs,
    io::{BufRead, BufReader, Write},
    process::{Command, Stdio},
    time::{SystemTime, UNIX_EPOCH},
};

use serde_json::{Value, json};

#[test]
fn mcp_stdio_initialize_resources_and_local_tools() {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let raw_root =
        std::env::temp_dir().join(format!("opendash-mcp-test-{}-{nanos}", std::process::id()));
    fs::create_dir_all(&raw_root).unwrap();
    let site_root = fs::canonicalize(&raw_root).unwrap();

    let mut child = Command::new(env!("CARGO_BIN_EXE_opendash"))
        .arg("mcp")
        .env("OPENDASH_SITE_ROOT", &site_root)
        .env_remove("OPENDASH_TOKEN")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();

    let mut stdin = child.stdin.take().unwrap();
    let stdout = child.stdout.take().unwrap();
    let mut reader = BufReader::new(stdout);

    let requests = [
        json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {} }),
        json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }),
        json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/list" }),
        json!({ "jsonrpc": "2.0", "id": 3, "method": "resources/list" }),
        json!({ "jsonrpc": "2.0", "id": 4, "method": "resources/read", "params": { "uri": "opendash://docs/ai" } }),
        json!({ "jsonrpc": "2.0", "id": 5, "method": "tools/call", "params": { "name": "schema_get", "arguments": { "kind": "blueprint" } } }),
        json!({ "jsonrpc": "2.0", "id": 6, "method": "tools/call", "params": { "name": "theme_scaffold", "arguments": { "slug": "mcp-demo", "name": "MCP Demo" } } }),
        json!({ "jsonrpc": "2.0", "id": 7, "method": "tools/call", "params": { "name": "theme_check", "arguments": { "path": site_root.join("themes/mcp-demo").to_string_lossy() } } }),
        json!({ "jsonrpc": "2.0", "id": 8, "method": "tools/call", "params": { "name": "site_info", "arguments": {} } }),
        json!({"jsonrpc":"2.0","id":9,"method":"resources/read","params":{"uri":"opendash://schemas/field"}}),
        json!({"jsonrpc":"2.0","id":10,"method":"resources/read","params":{"uri":"opendash://schemas/field-set"}}),
        json!({"jsonrpc":"2.0","id":11,"method":"resources/read","params":{"uri":"opendash://schemas/plugin"}}),
    ];

    for req in &requests {
        writeln!(stdin, "{}", serde_json::to_string(req).unwrap()).unwrap();
    }
    stdin.flush().unwrap();
    drop(stdin);

    let mut responses = Vec::new();
    let mut line = String::new();
    while reader.read_line(&mut line).unwrap() > 0 {
        let parsed: Value = serde_json::from_str(line.trim()).unwrap();
        responses.push(parsed);
        line.clear();
    }

    let status = child.wait().unwrap();
    assert!(status.success());
    assert_eq!(responses.len(), 11);
    for (response, kind) in responses[8..].iter().zip(["field", "field-set", "plugin"]) {
        let doc: Value =
            serde_json::from_str(response["result"]["contents"][0]["text"].as_str().unwrap())
                .unwrap();
        assert_eq!(
            doc,
            opendash_core::schemas::schema_json_for_kind(kind).unwrap()
        );
    }

    assert_eq!(responses[0]["result"]["protocolVersion"], "2024-11-05");
    let tools = responses[1]["result"]["tools"].as_array().unwrap();
    assert_eq!(tools.len(), 27);
    let schema = |name: &str| {
        let tool = tools.iter().find(|t| t["name"] == name).unwrap();
        &tool["inputSchema"]
    };
    let starter = schema("theme_starter");
    assert_eq!(
        starter["required"],
        serde_json::json!(["slug", "blueprint"])
    );
    assert_eq!(starter["properties"]["apply"]["default"], false);
    assert_eq!(starter["properties"]["preview_token"]["type"], "string");
    let audit = schema("theme_audit");
    assert_eq!(audit["required"], serde_json::json!(["slug"]));
    assert_eq!(audit["properties"]["revision_id"]["type"], "string");
    assert_eq!(audit["properties"]["blueprint"]["type"], "object");
    assert_eq!(audit["additionalProperties"], false);
    for expected in [
        "commerce_overview",
        "commerce_list_attributes",
        "commerce_upsert_attribute",
        "commerce_upsert_product",
        "commerce_list_orders",
        "commerce_adjust_inventory",
        "moderate_commerce_review",
        "list_theme_icons",
        "list_blocks",
        "get_block_schema",
    ] {
        assert!(
            tools.iter().any(|t| t["name"] == expected),
            "missing {expected}"
        );
    }
    assert_eq!(
        responses[2]["result"]["resources"]
            .as_array()
            .unwrap()
            .len(),
        9
    );
    assert!(
        responses[3]["result"]["contents"][0]["text"]
            .as_str()
            .unwrap()
            .contains("OpenDash CMS")
    );
    assert!(
        responses[4]["result"]["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("blueprint_version")
    );
    assert_eq!(responses[5]["result"]["isError"], false);
    assert_eq!(responses[6]["result"]["isError"], false);
    assert_eq!(responses[7]["result"]["isError"], true); // site_info without OPENDASH_TOKEN

    let _ = fs::remove_dir_all(&site_root);
}
