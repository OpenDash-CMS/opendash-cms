pub mod prompts;
pub mod resources;
pub mod tools;

use std::io::{self, BufRead, BufWriter, Write};

use serde_json::{Value, json};

const MAX_MCP_LINE_BYTES: usize = 4 * 1024 * 1024;

pub fn run_mcp_stdio() -> i32 {
    let stdin = io::stdin();
    let stdout = io::stdout();
    let mut reader = io::BufReader::new(stdin.lock());
    let mut writer = BufWriter::new(stdout.lock());

    let mut line_buf = Vec::with_capacity(4096);
    loop {
        line_buf.clear();
        let read = match reader.read_until(b'\n', &mut line_buf) {
            Ok(n) => n,
            Err(err) => {
                eprintln!("opendash-mcp stdin read error: {err}");
                return 1;
            }
        };
        if read == 0 {
            break;
        }
        if line_buf.len() > MAX_MCP_LINE_BYTES {
            let err_resp = json!({
                "jsonrpc": "2.0",
                "id": Value::Null,
                "error": { "code": -32600, "message": "Request exceeds 4 MiB limit" }
            });
            let _ = write_json_line(&mut writer, &err_resp);
            continue;
        }
        let trimmed = match std::str::from_utf8(&line_buf) {
            Ok(s) => s.trim(),
            Err(_) => continue,
        };
        if trimmed.is_empty() {
            continue;
        }
        let req: Value = match serde_json::from_str(trimmed) {
            Ok(v) => v,
            Err(err) => {
                let err_resp = json!({
                    "jsonrpc": "2.0",
                    "id": Value::Null,
                    "error": { "code": -32700, "message": format!("Parse error: {err}") }
                });
                let _ = write_json_line(&mut writer, &err_resp);
                continue;
            }
        };

        let id = req.get("id").cloned();
        let method = req.get("method").and_then(|v| v.as_str()).unwrap_or("");
        let params = req.get("params").cloned().unwrap_or_else(|| json!({}));

        // JSON-RPC notifications have no id and expect no response.
        if id.is_none() || method == "notifications/initialized" {
            continue;
        }
        let req_id = id.unwrap_or(Value::Null);

        let resp = match method {
            "initialize" => json!({
                "jsonrpc": "2.0",
                "id": req_id,
                "result": {
                    "protocolVersion": "2024-11-05",
                    "capabilities": {
                        "tools": {},
                        "resources": {},
                        "prompts": {}
                    },
                    "serverInfo": {
                        "name": "opendash-mcp",
                        "version": env!("CARGO_PKG_VERSION")
                    }
                }
            }),
            "ping" => json!({ "jsonrpc": "2.0", "id": req_id, "result": {} }),
            "tools/list" => json!({
                "jsonrpc": "2.0",
                "id": req_id,
                "result": tools::list_tools_json()
            }),
            "tools/call" => {
                let name = params.get("name").and_then(|v| v.as_str()).unwrap_or("");
                let args = params
                    .get("arguments")
                    .cloned()
                    .unwrap_or_else(|| json!({}));
                json!({
                    "jsonrpc": "2.0",
                    "id": req_id,
                    "result": tools::call_tool(name, &args)
                })
            }
            "resources/list" => json!({
                "jsonrpc": "2.0",
                "id": req_id,
                "result": resources::list_resources_json()
            }),
            "resources/read" => {
                let uri = params.get("uri").and_then(|v| v.as_str()).unwrap_or("");
                match resources::read_resource_json(uri) {
                    Ok(res) => json!({ "jsonrpc": "2.0", "id": req_id, "result": res }),
                    Err(msg) => json!({
                        "jsonrpc": "2.0",
                        "id": req_id,
                        "error": { "code": -32602, "message": msg }
                    }),
                }
            }
            "prompts/list" => json!({
                "jsonrpc": "2.0",
                "id": req_id,
                "result": prompts::list_prompts_json()
            }),
            "prompts/get" => {
                let name = params.get("name").and_then(|v| v.as_str()).unwrap_or("");
                let args = params
                    .get("arguments")
                    .cloned()
                    .unwrap_or_else(|| json!({}));
                match prompts::get_prompt_json(name, &args) {
                    Ok(res) => json!({ "jsonrpc": "2.0", "id": req_id, "result": res }),
                    Err(msg) => json!({
                        "jsonrpc": "2.0",
                        "id": req_id,
                        "error": { "code": -32602, "message": msg }
                    }),
                }
            }
            _ => json!({
                "jsonrpc": "2.0",
                "id": req_id,
                "error": { "code": -32601, "message": format!("Method not found: {method}") }
            }),
        };

        if write_json_line(&mut writer, &resp).is_err() {
            return 1;
        }
    }
    0
}

fn write_json_line<W: Write>(writer: &mut W, value: &Value) -> io::Result<()> {
    let line = serde_json::to_string(value).unwrap_or_else(|_| "{}".to_string());
    writer.write_all(line.as_bytes())?;
    writer.write_all(b"\n")?;
    writer.flush()
}

pub mod seo_tools;
mod seo_stdio;
