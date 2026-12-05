use super::*;

pub const MAX_CUSTOM_HOOK_DEPTH: u8 = 4;

pub const MAX_CUSTOM_HOOK_CALLS: usize = 16;

pub const MAX_CUSTOM_HOOK_PAYLOAD_BYTES: usize = 256 * 1024;

#[derive(Debug, Clone, Default)]
pub struct HostP4Counters {
    pub custom_hook_calls: usize,
    pub media_uploads: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CustomHookEmitReq {
    pub event: String,
    #[serde(default)]
    pub payload: Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CustomFilterApplyReq {
    pub filter_name: String,
    #[serde(default)]
    pub value: Value,
    #[serde(default)]
    pub context: Option<Value>,
}

/// Checks Package 4 action/route capability scoping.
/// Routes (`RouteGet` / `RoutePost`) never bypass this check when `capabilities: []` is empty.
pub(crate) fn has_p4_scoped_cap(
    execution_mode: HookExecutionMode,
    action_caps: Option<&[String]>,
    req_cap: &str,
) -> bool {
    match action_caps {
        Some(caps) => caps.iter().any(|c| c == req_cap),
        None => !matches!(
            execution_mode,
            HookExecutionMode::RouteGet | HookExecutionMode::RoutePost
        ),
    }
}
