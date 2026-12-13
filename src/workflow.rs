//! Offline workflow node-type coverage against a saved server catalog.
use crate::{MAX_OBJECT_INFO_BYTES, compare::catalog, decode_json_text};
use anyhow::{Context, Result, bail};
use serde_json::{Value, json};
use std::collections::BTreeMap;

/// This checks node-type presence, not graph validity or plugin installation.
pub fn audit_workflow(catalog_bytes: &[u8], workflow_bytes: &[u8]) -> Result<Value> {
    let nodes = catalog(catalog_bytes)?;
    if workflow_bytes.len() as u64 > MAX_OBJECT_INFO_BYTES {
        bail!("workflow exceeds the 256 MiB safety limit");
    }
    let workflow: Value = serde_json::from_str(&decode_json_text(workflow_bytes)?)
        .context("invalid workflow JSON")?;
    let root = workflow
        .as_object()
        .context("workflow must be a JSON object")?;
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    let format;
    if let Some(entries) = root.get("nodes").and_then(Value::as_array) {
        format = "ui_workflow";
        for entry in entries {
            let name = entry["type"]
                .as_str()
                .filter(|s| !s.is_empty())
                .context("UI workflow contains a node without a nonempty type")?;
            *counts.entry(name.to_owned()).or_default() += 1;
        }
    } else {
        format = "api_prompt";
        let prompt = if let Some(wrapped) = root.get("prompt") {
            wrapped
                .as_object()
                .context("wrapped prompt must be a JSON object")?
        } else {
            root
        };
        for entry in prompt.values() {
            let name = entry["class_type"]
                .as_str()
                .filter(|s| !s.is_empty())
                .context("API prompt contains a node without a nonempty class_type")?;
            if !entry["inputs"].is_object() {
                bail!("API prompt node inputs must be a JSON object");
            }
            *counts.entry(name.to_owned()).or_default() += 1;
        }
    }

    let mut listed = Vec::new();
    let mut unlisted = Vec::new();
    let mut listed_instances = 0;
    let mut unlisted_instances = 0;
    for (name, count) in counts {
        let row = json!({"node_type": name, "instances": count});
        if nodes.contains_key(&name) {
            listed_instances += count;
            listed.push(row);
        } else {
            unlisted_instances += count;
            unlisted.push(row);
        }
    }
    Ok(json!({
        "format": format,
        "node_instances": listed_instances + unlisted_instances,
        "listed_instances": listed_instances,
        "unlisted_instances": unlisted_instances,
        "listed_type_count": listed.len(),
        "unlisted_type_count": unlisted.len(),
        "listed_types": listed,
        "unlisted_types": unlisted,
        "notes": [
            "Checks only exact node-type names against this saved catalog, not execution, models, connections, input values or plugin availability.",
            "UI-only nodes, reroutes, notes, and subgraph wrappers may legitimately be absent from a server catalog; nested subgraphs are not expanded.",
            "Only node-type names and counts are included. Prompts, widget values, paths and node IDs are not copied into the report."
        ]
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    const CAT: &[u8] = br#"{"LoadImage":{},"SaveImage":{}}"#;
    #[test]
    fn checks_api_prompt_without_copying_values() {
        let prompt = br#"{"1":{"class_type":"LoadImage","inputs":{"image":"private.png"}},"2":{"class_type":"Custom","inputs":{"text":"secret prompt"}},"3":{"class_type":"Custom","inputs":{}}}"#;
        let r = audit_workflow(CAT, prompt).unwrap();
        assert_eq!(r["format"], "api_prompt");
        assert_eq!(r["listed_instances"], 1);
        assert_eq!(r["unlisted_instances"], 2);
        assert_eq!(r["unlisted_type_count"], 1);
        assert_eq!(r["unlisted_types"][0]["node_type"], "Custom");
        assert!(!r.to_string().contains("secret prompt"));
        assert!(!r.to_string().contains("private.png"));
    }
    #[test]
    fn checks_ui_workflow_and_explains_virtual_nodes() {
        let workflow = br#"{"nodes":[{"id":1,"type":"SaveImage"},{"id":2,"type":"Note","widgets_values":["private text"]}],"links":[]}"#;
        let r = audit_workflow(CAT, workflow).unwrap();
        assert_eq!(r["format"], "ui_workflow");
        assert_eq!(r["unlisted_types"][0]["node_type"], "Note");
        assert!(!r.to_string().contains("private text"));
    }
    #[test]
    fn supports_wrapped_prompt_and_empty_workflow() {
        let r = audit_workflow(CAT, br#"{"client_id":"private","prompt":{}}"#).unwrap();
        assert_eq!(r["node_instances"], 0);
        assert!(!r.to_string().contains("client_id"));
    }
    #[test]
    fn rejects_malformed_node_records() {
        assert!(audit_workflow(CAT, br#"{"nodes":[{}]}"#).is_err());
        assert!(audit_workflow(CAT, br#"{"1":{"class_type":"LoadImage"}}"#).is_err());
        assert!(audit_workflow(b"[]", b"{}").is_err());
    }
}
