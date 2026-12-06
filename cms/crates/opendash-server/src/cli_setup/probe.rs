use std::{
    env,
    ffi::OsString,
    io::{Read, Write},
    net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, TcpStream},
    time::Duration,
};

use super::{parse_port_str, take_flag_value};
use crate::{config::load_portable_config, paths::SitePaths, strip_os_prefix};

const MAX_HEALTH_RESPONSE_BYTES: usize = 64 * 1024;

pub(super) enum ProbeError {
    Unreachable(String),
    InvalidResponse(String),
}

pub(super) fn resolve_health_target(
    resolved_paths: Option<&SitePaths>,
    cli_port: Option<u16>,
    cli_bind: Option<IpAddr>,
) -> Result<(IpAddr, u16, String), ProbeError> {
    let portable = match resolved_paths {
        Some(p) => load_portable_config(p).ok(),
        None => SitePaths::from_env()
            .ok()
            .and_then(|p| load_portable_config(&p).ok()),
    };

    let port = if let Some(p) = cli_port {
        p
    } else if let Ok(raw) = env::var("OPENDASH_PORT")
        && !raw.trim().is_empty()
    {
        parse_port_str(&raw, "OPENDASH_PORT").map_err(ProbeError::InvalidResponse)?
    } else if let Some(ref cfg) = portable {
        cfg.port
    } else {
        18766
    };

    let ip = if let Some(b) = cli_bind {
        b
    } else if let Ok(raw) = env::var("OPENDASH_BIND_ADDR")
        && !raw.trim().is_empty()
    {
        match raw.trim() {
            "127.0.0.1" | "0.0.0.0" => IpAddr::V4(Ipv4Addr::LOCALHOST),
            "::1" | "::" => IpAddr::V6(Ipv6Addr::LOCALHOST),
            other => {
                return Err(ProbeError::InvalidResponse(format!(
                    "Invalid OPENDASH_BIND_ADDR '{other}'."
                )));
            }
        }
    } else if let Some(ref cfg) = portable
        && cfg.listen_ip == "::1"
    {
        IpAddr::V6(Ipv6Addr::LOCALHOST)
    } else {
        IpAddr::V4(Ipv4Addr::LOCALHOST)
    };

    let host_hdr = match ip {
        IpAddr::V6(_) => format!("[::1]:{port}"),
        IpAddr::V4(_) => format!("127.0.0.1:{port}"),
    };
    Ok((ip, port, format!("http://{host_hdr}/api/health")))
}

fn decode_chunked_body(raw: &[u8]) -> Result<Vec<u8>, String> {
    let mut cursor = raw;
    let mut out = Vec::with_capacity(raw.len());
    loop {
        let Some(crlf) = cursor.windows(2).position(|w| w == b"\r\n") else {
            return Err("Incomplete HTTP chunked size line.".to_owned());
        };
        let size_line = std::str::from_utf8(&cursor[..crlf])
            .map_err(|_| "Non-UTF8 HTTP chunk size line.".to_owned())?;
        let hex = size_line.split(';').next().unwrap_or("").trim();
        let len = usize::from_str_radix(hex, 16)
            .map_err(|_| format!("Invalid HTTP chunk size '{hex}'."))?;
        cursor = &cursor[crlf + 2..];
        if len == 0 {
            return Ok(out);
        }
        if cursor.len() < len + 2 || &cursor[len..len + 2] != b"\r\n" {
            return Err("Truncated HTTP chunk payload.".to_owned());
        }
        out.extend_from_slice(&cursor[..len]);
        cursor = &cursor[len + 2..];
    }
}

pub(super) fn probe_loopback_health(
    ip: IpAddr,
    port: u16,
    timeout: Duration,
) -> Result<u16, ProbeError> {
    let host_hdr = match ip {
        IpAddr::V6(_) => format!("[::1]:{port}"),
        IpAddr::V4(_) => format!("127.0.0.1:{port}"),
    };
    let mut stream = TcpStream::connect_timeout(&SocketAddr::new(ip, port), timeout)
        .map_err(|e| ProbeError::Unreachable(e.to_string()))?;
    stream
        .set_read_timeout(Some(timeout))
        .and_then(|()| stream.set_write_timeout(Some(timeout)))
        .map_err(|e| ProbeError::Unreachable(format!("Failed to configure socket timeout: {e}")))?;

    let req = format!(
        "GET /api/health HTTP/1.1\r\nHost: {host_hdr}\r\nConnection: close\r\nAccept: application/json\r\n\r\n"
    );
    stream
        .write_all(req.as_bytes())
        .and_then(|()| stream.flush())
        .map_err(|e| ProbeError::Unreachable(e.to_string()))?;

    let mut raw = Vec::with_capacity(2048);
    let mut chunk = [0u8; 4096];
    loop {
        match stream.read(&mut chunk) {
            Ok(0) => break,
            Ok(n) => {
                if raw.len() + n > MAX_HEALTH_RESPONSE_BYTES {
                    return Err(ProbeError::InvalidResponse(
                        "Healthcheck response exceeded 64 KiB cap.".to_owned(),
                    ));
                }
                raw.extend_from_slice(&chunk[..n]);
            }
            Err(e) => {
                return Err(ProbeError::InvalidResponse(format!(
                    "HTTP read failed: {e}"
                )));
            }
        }
    }

    let Some(split) = raw.windows(4).position(|w| w == b"\r\n\r\n") else {
        return Err(ProbeError::InvalidResponse(
            "Malformed HTTP response (missing header separator).".to_owned(),
        ));
    };
    let hdr_str = std::str::from_utf8(&raw[..split])
        .map_err(|_| ProbeError::InvalidResponse("Non-UTF8 HTTP headers.".to_owned()))?;
    let mut lines = hdr_str.split("\r\n");
    let status_line = lines.next().unwrap_or("");
    let code: u16 = status_line
        .split_whitespace()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .ok_or_else(|| {
            ProbeError::InvalidResponse(format!("Invalid HTTP status line '{status_line}'."))
        })?;
    let is_chunked = lines.any(|line| {
        if let Some((k, v)) = line.split_once(':') {
            k.trim().eq_ignore_ascii_case("transfer-encoding")
                && v.to_ascii_lowercase().contains("chunked")
        } else {
            false
        }
    });

    if code != 200 {
        return Err(ProbeError::InvalidResponse(format!(
            "HTTP {code} from /api/health."
        )));
    }

    let raw_body = &raw[split + 4..];
    let decoded;
    let body_bytes = if is_chunked {
        decoded = decode_chunked_body(raw_body).map_err(ProbeError::InvalidResponse)?;
        decoded.as_slice()
    } else {
        raw_body
    };
    let val: serde_json::Value = serde_json::from_slice(body_bytes)
        .map_err(|e| ProbeError::InvalidResponse(format!("Invalid /api/health JSON: {e}")))?;
    if val.get("status").and_then(|s| s.as_str()) != Some("ok") {
        return Err(ProbeError::InvalidResponse(
            "Health JSON missing \"status\":\"ok\".".to_owned(),
        ));
    }
    Ok(code)
}

pub fn run_healthcheck_subcommand(args: &[OsString]) -> i32 {
    let mut port: Option<u16> = None;
    let mut timeout_ms: u64 = 2000;
    let mut json_mode = false;
    let mut i = 0;

    while i < args.len() {
        let arg = &args[i];
        if arg == "--json" {
            json_mode = true;
            i += 1;
        } else if arg == "--port" {
            match take_flag_value(args, &mut i, "--port")
                .and_then(|v| parse_port_str(&v.to_string_lossy(), "--port"))
            {
                Ok(p) => port = Some(p),
                Err(e) => {
                    eprintln!("Error: {e}");
                    return 1;
                }
            }
        } else if let Some(rest) = strip_os_prefix(arg, "--port=") {
            match parse_port_str(&rest.to_string_lossy(), "--port=") {
                Ok(p) => port = Some(p),
                Err(e) => {
                    eprintln!("Error: {e}");
                    return 1;
                }
            }
            i += 1;
        } else if arg == "--timeout-ms" {
            match take_flag_value(args, &mut i, "--timeout-ms")
                .and_then(|v| {
                    v.to_string_lossy()
                        .parse::<u64>()
                        .map_err(|_| "Invalid --timeout-ms.".to_owned())
                })
                .and_then(|ms| {
                    if ms == 0 {
                        Err("--timeout-ms must be > 0.".to_owned())
                    } else {
                        Ok(ms)
                    }
                }) {
                Ok(ms) => timeout_ms = ms,
                Err(e) => {
                    eprintln!("Error: {e}");
                    return 1;
                }
            }
        } else if let Some(rest) = strip_os_prefix(arg, "--timeout-ms=") {
            match rest.to_string_lossy().parse::<u64>() {
                Ok(ms) if ms > 0 => timeout_ms = ms,
                _ => {
                    eprintln!("Error: Invalid --timeout-ms.");
                    return 1;
                }
            }
            i += 1;
        } else {
            eprintln!(
                "Unknown argument '{}'. Usage: opendash healthcheck [--site <dir>] [--port <u16>] [--timeout-ms <ms>] [--json]",
                arg.to_string_lossy()
            );
            return 1;
        }
    }

    let target = resolve_health_target(None, port, None);
    let (url, res) = match target {
        Ok((ip, p, url)) => {
            let r = probe_loopback_health(ip, p, Duration::from_millis(timeout_ms));
            (url, r)
        }
        Err(e) => (String::from("http://127.0.0.1:18766/api/health"), Err(e)),
    };

    match res {
        Ok(status) => {
            if json_mode {
                println!(
                    "{}",
                    serde_json::json!({ "ok": true, "url": url, "status": status })
                );
            } else {
                println!("OK {url} ({status})");
            }
            0
        }
        Err(ProbeError::Unreachable(msg) | ProbeError::InvalidResponse(msg)) => {
            if json_mode {
                println!(
                    "{}",
                    serde_json::json!({ "ok": false, "url": url, "error": msg })
                );
            } else {
                eprintln!("FAIL {url}: {msg}");
            }
            1
        }
    }
}

#[cfg(test)]
mod tests {
    use super::decode_chunked_body;

    #[test]
    fn decodes_http_chunked_transfer_encoding() {
        let payload = b"a;ext=1\r\n{\"status\":\r\n6\r\n\"ok\"}\n\r\n0\r\n\r\n";
        let out = decode_chunked_body(payload).expect("decode chunked body");
        assert_eq!(
            out,
            br#"{"status":"ok"}"#.iter().copied().chain([b'\n']).collect::<Vec<u8>>()
        );
    }
}
