//! Compare complete catalog snapshots, without retaining input values in reports.
use crate::{MAX_OBJECT_INFO_BYTES, choice_array, decode_json_text};
use anyhow::{Context, Result, bail};
use serde_json::{Map, Value, json};
use std::collections::BTreeSet;

pub(crate) fn catalog(input: &[u8]) -> Result<Map<String, Value>> {
    if input.len() as u64 > MAX_OBJECT_INFO_BYTES {
        bail!("catalog exceeds the 256 MiB safety limit");
    }
    let mut parsed: Value =
        serde_json::from_str(&decode_json_text(input)?).context("invalid catalog JSON")?;
    let nodes = parsed
        .as_object_mut()
        .context("catalog must be a JSON object")?;
    if nodes.values().any(|node| !node.is_object()) {
        bail!("catalog node definitions must be JSON objects");
    }
    Ok(std::mem::take(nodes))
}

fn metrics(node: Option<&Value>) -> Result<(u64, u64)> {
    let Some(node) = node else { return Ok((0, 0)) };
    let mut choices = 0;
    for section in ["required", "optional", "hidden"] {
        if let Some(inputs) = node["input"][section].as_object() {
            for spec in inputs.values() {
                choices += choice_array(spec).map_or(0, |a| a.len() as u64);
            }
        }
    }
    Ok((serde_json::to_vec(node)?.len() as u64, choices))
}

/// Compare all definitions, not just a previously truncated top-N report.
pub fn compare_catalogs(before: &[u8], after: &[u8], top: usize) -> Result<Value> {
    if !(1..=1000).contains(&top) {
        bail!("top must be between 1 and 1000");
    }
    let a = catalog(before)?;
    let b = catalog(after)?;
    let names: BTreeSet<_> = a.keys().chain(b.keys()).collect();
    let (mut added, mut removed, mut modified, mut unchanged) = (0, 0, 0, 0);
    let (mut old_bytes, mut new_bytes, mut old_choices, mut new_choices) = (0, 0, 0, 0);
    let mut changes = Vec::new();
    for name in names {
        let old = a.get(name);
        let new = b.get(name);
        let (ob, oc) = metrics(old)?;
        let (nb, nc) = metrics(new)?;
        old_bytes += ob;
        new_bytes += nb;
        old_choices += oc;
        new_choices += nc;
        let status = match (old, new) {
            (None, Some(_)) => {
                added += 1;
                "added"
            }
            (Some(_), None) => {
                removed += 1;
                "removed"
            }
            (Some(x), Some(y)) if x != y => {
                modified += 1;
                "modified"
            }
            _ => {
                unchanged += 1;
                continue;
            }
        };
        changes.push(json!({
            "node": name, "status": status,
            "before_bytes": ob, "after_bytes": nb, "delta_bytes": nb as i64 - ob as i64,
            "before_choices": oc, "after_choices": nc, "delta_choices": nc as i64 - oc as i64
        }));
    }
    changes.sort_by(|a, b| {
        let magnitude = |v: &Value| v["delta_bytes"].as_i64().unwrap_or(0).unsigned_abs();
        magnitude(b)
            .cmp(&magnitude(a))
            .then_with(|| a["node"].as_str().cmp(&b["node"].as_str()))
    });
    let count = changes.len();
    changes.truncate(top);
    Ok(json!({
        "before": {"node_count": a.len(), "definition_bytes": old_bytes, "choice_count": old_choices},
        "after": {"node_count": b.len(), "definition_bytes": new_bytes, "choice_count": new_choices},
        "delta_definition_bytes": new_bytes as i64 - old_bytes as i64,
        "delta_choice_count": new_choices as i64 - old_choices as i64,
        "added": added, "removed": removed, "modified": modified, "unchanged": unchanged,
        "changed_nodes": changes, "omitted_changed_nodes": count.saturating_sub(top),
        "notes": ["All catalog definitions are compared by JSON value, independent of key order.",
                  "Rows are ranked by absolute serialized-size change; equal-size edits are included.",
                  "Counts are complete even if rows are truncated. Raw option values and file paths are not included; node names may still be sensitive."]
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn finds_add_remove_and_same_size_edits() {
        let a = br#"{"Gone":{},"Edit":{"x":"a"},"Same":{"b":2,"a":1}}"#;
        let b = br#"{"New":{},"Edit":{"x":"b"},"Same":{"a":1,"b":2}}"#;
        let r = compare_catalogs(a, b, 10).unwrap();
        assert_eq!(r["added"], 1);
        assert_eq!(r["removed"], 1);
        assert_eq!(r["modified"], 1);
        assert_eq!(r["unchanged"], 1);
        let edit = r["changed_nodes"]
            .as_array()
            .unwrap()
            .iter()
            .find(|row| row["node"] == "Edit")
            .unwrap();
        assert_eq!(edit["delta_bytes"], 0);
    }
    #[test]
    fn counts_full_catalog_and_hides_option_values() {
        let a = br#"{"N":{"input":{"required":{"x":[["private-name"]]}}}}"#;
        let b =
            br#"{"N":{"input":{"required":{"x":[["private-name","other-private"]]}}},"New":{}}"#;
        let r = compare_catalogs(a, b, 1).unwrap();
        assert_eq!(r["delta_choice_count"], 1);
        assert_eq!(r["omitted_changed_nodes"], 1);
        assert!(!r.to_string().contains("private-name"));
    }
    #[test]
    fn rejects_invalid_catalogs_and_limits() {
        assert!(compare_catalogs(b"[]", b"{}", 10).is_err());
        assert!(compare_catalogs(b"{\"x\":1}", b"{}", 10).is_err());
        assert!(compare_catalogs(b"{}", b"{}", 0).is_err());
        assert_eq!(compare_catalogs(b"{}", b"{}", 1).unwrap()["modified"], 0);
    }
}
