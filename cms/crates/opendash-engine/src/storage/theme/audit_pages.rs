//! One bounded output window. Hash even the rows outside it so continuations
//! cannot mix inventories. Keep only the current AST's policy annotations.
use crate::error::{ApiError, ApiResult};
use axum::http::StatusCode;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::time::{Duration, Instant};

const LIMIT: usize = 512 * 1024;
const META: usize = 192 * 1024;
pub(super) struct Page {
    deadline: Instant,
    expected: Option<String>,
    start: usize,
    count: usize,
    emitted: [usize; 3],
    rows: Vec<Value>,
    bytes: usize,
    full: bool,
    hash: Sha256,
}

impl Page {
    pub fn new(request: &Value) -> ApiResult<Self> {
        let invalid = || ApiError::bad_request("invalid_inventory_cursor");
        let obj = request.as_object().ok_or_else(invalid)?;
        let (start, expected) = if obj.is_empty() {
            (0, None)
        } else {
            let cursor = request["cursor"].as_str().ok_or_else(invalid)?;
            let (digest, offset) = cursor
                .strip_prefix("v2.")
                .and_then(|x| x.split_once('.'))
                .ok_or_else(invalid)?;
            let n = offset.parse::<usize>().map_err(|_| invalid())?;
            if obj.len() != 1
                || n == 0
                || n.to_string() != offset
                || digest.len() != 64
                || !digest
                    .bytes()
                    .all(|b| b.is_ascii_digit() || matches!(b, b'a'..=b'f'))
            {
                return Err(invalid());
            }
            (n, Some(digest.to_owned()))
        };
        Ok(Self {
            deadline: Instant::now() + Duration::from_secs(30),
            expected,
            start,
            count: 0,
            emitted: [0; 3],
            rows: vec![],
            bytes: 0,
            full: false,
            hash: Sha256::new(),
        })
    }
    pub fn expired(&self) -> bool {
        Instant::now() >= self.deadline
    }
    pub fn bind(&mut self, bytes: &[u8]) {
        self.hash.update((bytes.len() as u64).to_be_bytes());
        self.hash.update(bytes);
    }
    pub fn emit(&mut self, kind: usize, value: &Value) {
        let row = json!({"row_type":(["target","block","reference"][kind]),"data":value});
        let bytes = serde_json::to_vec(&row).unwrap();
        self.bind(&bytes);
        self.count += 1;
        if self.count <= self.start || self.full {
            return;
        }
        if self.emitted[kind] >= [200, 500, 500][kind]
            || self.bytes + bytes.len() + 1 > LIMIT - META
        {
            self.full = true;
            return;
        }
        self.bytes += bytes.len() + 1;
        self.emitted[kind] += 1;
        self.rows.push(row);
    }
    pub fn finish(
        mut self,
        mut report: Value,
        scanned: [usize; 3],
        interrupted: bool,
    ) -> ApiResult<Value> {
        if self.expired() {
            return Err(ApiError(
                StatusCode::REQUEST_TIMEOUT,
                "audit_timeout".into(),
            ));
        }
        self.bind(report.to_string().as_bytes());
        self.bind(&[interrupted as u8]);
        let snapshot = format!("{:x}", self.hash.finalize());
        if self.expected.as_ref().is_some_and(|x| *x != snapshot) {
            return Err(ApiError::conflict("stale_revision"));
        }
        if self.start != 0 && self.start >= self.count {
            return Err(ApiError::bad_request("invalid_inventory_cursor"));
        }
        let large = || {
            ApiError(
                StatusCode::UNPROCESSABLE_ENTITY,
                "audit_row_too_large".into(),
            )
        };
        if self.full && self.rows.is_empty() {
            return Err(large());
        }
        if self.count != scanned.iter().sum::<usize>() {
            return Err(ApiError::internal("inconsistent inventory"));
        }
        let end = self.start + self.rows.len();
        let next = (end < self.count).then(|| format!("v2.{snapshot}.{end}"));
        let [targets, blocks, references] = scanned;
        report["editability"] = json!({"version":2,"snapshot":snapshot,"start":self.start,
          "next_cursor":next,"rows":[],"scan_interrupted":interrupted,
          "scanned":{"targets":targets,"blocks":blocks,"references":references}});
        let total = report["counts"]["errors"].as_u64().unwrap_or(0)
            + report["counts"]["warnings"].as_u64().unwrap_or(0);
        // Reserve the same diagnostic budget on every page, even the last.
        let mut size = 0;
        let list = report["diagnostics"].as_array_mut().unwrap();
        list.truncate(
            list.iter()
                .take_while(|v| {
                    size += v.to_string().len() + 1;
                    size <= META - 8192
                })
                .count(),
        );
        let omitted = total.saturating_sub(list.len() as u64);
        report["diagnostics_omitted"] = omitted.into();
        if interrupted || omitted > 0 {
            report["truncated"] = true.into();
            if report["status"] == "pass" {
                report["status"] = "review".into()
            }
        }
        report["editability"]["rows"] = Value::Array(self.rows);
        if report.to_string().len() > LIMIT {
            return Err(large());
        }
        Ok(report)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sample(req: Value, count: usize, last: bool) -> ApiResult<Value> {
        let mut p = Page::new(&req)?;
        for n in 0..count {
            p.emit(1, &json!({"n":n,"flag":last&&n+1==count}))
        }
        p.finish(
            json!({"counts":{},"diagnostics":[],"status":"pass","truncated":false}),
            [0, count, 0],
            false,
        )
    }
    #[test]
    fn boundaries_and_continuations() {
        for n in [0, 499, 500, 501, 513] {
            let first = sample(json!({}), n, false).unwrap();
            let page = &first["editability"];
            assert_eq!(page["rows"].as_array().unwrap().len(), n.min(500));
            assert_eq!(first["truncated"], false);
            assert_eq!(page["next_cursor"].is_null(), n <= 500);
            if n > 500 {
                let req = json!({"cursor":page["next_cursor"]});
                let second = sample(req.clone(), n, false).unwrap();
                assert_eq!(second["editability"]["start"], 500);
                assert_eq!(second["editability"]["rows"][0]["data"]["n"], 500);
                assert_eq!(sample(req, n, true).unwrap_err().0, StatusCode::CONFLICT);
            }
        }
        assert!(sample(json!({"cursor":"bad"}), 1, false).is_err());
    }

    #[test]
    fn target_reference_and_byte_limits() {
        for (kind, limit, width) in [(0, 200, 1), (2, 500, 1), (1, 3, 100_000)] {
            let window = |request| {
                let mut p = Page::new(&request).unwrap();
                for i in 0..=limit {
                    p.emit(kind, &json!({"number":i,"path":"x".repeat(width)}));
                }
                let mut totals = [0; 3];
                totals[kind] = limit + 1;
                let diagnostic = json!({"message":"x".repeat(1024)});
                let diagnostics = vec![diagnostic; 200];
                p.finish(json!({"counts":{"errors":200},"diagnostics":diagnostics,"status":"fail","truncated":false}),totals,false).unwrap()
            };
            let first = window(json!({}));
            assert!(first.to_string().len() <= LIMIT);
            let p = &first["editability"];
            assert_eq!(p["rows"].as_array().unwrap().len(), limit);
            let end = window(json!({"cursor":p["next_cursor"]}));
            assert_eq!(end["diagnostics"], first["diagnostics"]);
            assert!(end["diagnostics_omitted"].as_u64().unwrap() > 0);
            assert_eq!(end["editability"]["rows"][0]["data"]["number"], limit);
            assert!(end["editability"]["next_cursor"].is_null());
        }
    }

    #[test]
    fn no_false_completion_or_stalled_pages() {
        let report = json!({"counts":{},"diagnostics":[],"status":"pass","truncated":false});
        let mut p = Page::new(&json!({})).unwrap();
        p.emit(1, &json!({"path":"x".repeat(LIMIT)}));
        assert_eq!(
            p.finish(report.clone(), [0, 1, 0], false).unwrap_err().0,
            StatusCode::UNPROCESSABLE_ENTITY
        );
        let mut p = Page::new(&json!({})).unwrap();
        p.deadline = Instant::now();
        assert_eq!(
            p.finish(report.clone(), [0; 3], false).unwrap_err().0,
            StatusCode::REQUEST_TIMEOUT
        );
        let interrupted = Page::new(&json!({}))
            .unwrap()
            .finish(report, [0; 3], true)
            .unwrap();
        assert_eq!(interrupted["status"], "review");
        assert_eq!(interrupted["truncated"], true);
        assert_eq!(interrupted["editability"]["scan_interrupted"], true);
    }
}
