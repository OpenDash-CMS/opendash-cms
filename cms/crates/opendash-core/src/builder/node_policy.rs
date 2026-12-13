use super::{BlockNode, BuilderDocument, NodeMeta};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NodeEditPolicy {
    Structure,
    Locked,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PolicyIntent {
    Preserve,
    AdminCreate,
    AdminPolicyOnly,
}

#[derive(Debug, Serialize)]
pub struct PolicyViolation {
    pub code: &'static str,
    pub node_id: String,
    pub path: String,
    pub reason: &'static str,
}

impl PolicyViolation {
    pub fn new(id: &str, path: &str, reason: &'static str) -> Self {
        Self {
            code: "builder_policy_violation",
            node_id: id.into(),
            path: path.into(),
            reason,
        }
    }
}

pub fn node_policy(node: &BlockNode) -> Option<NodeEditPolicy> {
    node.meta.as_ref()?.edit_policy
}

pub fn contains_policy(nodes: &[BlockNode]) -> bool {
    nodes
        .iter()
        .any(|n| node_policy(n).is_some() || contains_policy(&n.children))
}

fn metadata(node: &BlockNode) -> NodeMeta {
    let mut m = node.meta.clone().unwrap_or_default();
    if m.visibility.as_ref().is_some_and(|v| v.is_empty()) {
        m.visibility = None;
    }
    m
}

/// Match positions on protected paths. An unprotected branch can move freely
/// only if neither its source nor destination contains a policy.
fn compare(
    old: &[BlockNode],
    new: &[BlockNode],
    path: &str,
    inherited: Option<NodeEditPolicy>,
    intent: PolicyIntent,
    changed: &mut Option<String>,
) -> Result<(), PolicyViolation> {
    use NodeEditPolicy::*;
    for i in 0..old.len().max(new.len()) {
        let a = old.get(i);
        let b = new.get(i);
        let here = format!("{path}[{i}]");
        let fail = |why| PolicyViolation::new(a.or(b).map_or("", |n| &n.id), &here, why);
        if inherited.is_none()
            && intent == PolicyIntent::Preserve
            && !a.is_some_and(|n| contains_policy(std::slice::from_ref(n)))
            && !b.is_some_and(|n| contains_policy(std::slice::from_ref(n)))
        {
            continue;
        }
        let (Some(a), Some(b)) = (a, b) else {
            return Err(fail("structure"));
        };
        if a.id != b.id || a.block_id != b.block_id {
            return Err(fail("structure"));
        }
        let mut ma = metadata(a);
        let mut mb = metadata(b);
        let local = ma.edit_policy;
        if ma.edit_policy != mb.edit_policy {
            if intent != PolicyIntent::AdminPolicyOnly {
                return Err(fail("policy"));
            }
            if inherited == Some(Locked) || changed.is_some() {
                return Err(fail("one_policy_required"));
            }
            *changed = Some(a.id.clone());
            ma.edit_policy = None;
            mb.edit_policy = None;
        }
        let effective = if inherited == Some(Locked) {
            inherited
        } else {
            local.or(inherited)
        };
        if intent == PolicyIntent::AdminPolicyOnly || effective == Some(Locked) {
            if a.props != b.props || ma != mb {
                return Err(fail("locked"));
            }
        } else if effective == Some(Structure) {
            ma.name = None;
            mb.name = None;
            if ma != mb {
                return Err(fail("metadata"));
            }
        }
        compare(
            &a.children,
            &b.children,
            &format!("{here}.children"),
            effective,
            intent,
            changed,
        )?;
    }
    Ok(())
}

pub fn check_node_policies(
    old: Option<&BuilderDocument>,
    new: Option<&BuilderDocument>,
    intent: PolicyIntent,
) -> Result<Option<String>, PolicyViolation> {
    if old.is_none() && intent == PolicyIntent::AdminCreate {
        return Ok(None);
    }
    let mut changed = None;
    compare(
        old.map_or(&[], |d| d.blocks.as_slice()),
        new.map_or(&[], |d| d.blocks.as_slice()),
        "blocks",
        None,
        if intent == PolicyIntent::AdminCreate {
            PolicyIntent::Preserve
        } else {
            intent
        },
        &mut changed,
    )?;
    if intent == PolicyIntent::AdminPolicyOnly && changed.is_none() {
        return Err(PolicyViolation::new("", "blocks", "one_policy_required"));
    }
    Ok(changed)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shared_policy_cases() {
        let v: serde_json::Value = serde_json::from_str(include_str!(
            "../../../../contracts/builder-policy-cases.json"
        ))
        .unwrap();
        let before: BuilderDocument = serde_json::from_value(v["before"].clone()).unwrap();
        for case in v["cases"].as_array().unwrap() {
            let after: BuilderDocument = serde_json::from_value(case["after"].clone()).unwrap();
            assert_eq!(
                check_node_policies(Some(&before), Some(&after), PolicyIntent::Preserve).is_ok(),
                case["allowed"].as_bool().unwrap(),
                "{}",
                case["name"]
            );
        }
        let mut next = before.clone();
        next.blocks[0].children[0].meta = None;
        assert_eq!(
            check_node_policies(Some(&before), Some(&next), PolicyIntent::AdminPolicyOnly)
                .unwrap()
                .as_deref(),
            Some("section")
        );
        next.blocks[0].children[0].children[1].meta = None;
        assert!(
            check_node_policies(Some(&before), Some(&next), PolicyIntent::AdminPolicyOnly).is_err()
        );
    }
}
