mod compare;
pub use compare::compare_catalogs;
mod workflow;
pub use workflow::audit_workflow;
mod fs_info;

use anyhow::{Context, Result, bail};
use serde_json::{Value, json};
use std::fs;
use std::io::{Read, Write};
use std::path::Path;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const MAX_OBJECT_INFO_BYTES: u64 = 256 * 1024 * 1024;
const SYNTH_MARKER: &str = ".comfyui-catalog-doctor-synthetic";
const SYNTH_MARKER_CONTENT: &str = "COMFYUI_CATALOG_DOCTOR_SYNTHETIC_V1\n";

pub fn now_unix_seconds() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

fn decode_json_text(input: &[u8]) -> Result<String> {
    if input.starts_with(&[0xFF, 0xFE]) {
        let body = &input[2..];
        if body.len() & 1 != 0 {
            bail!("UTF-16LE input has an incomplete trailing code unit");
        }
        let units: Vec<u16> = body
            .as_chunks::<2>()
            .0
            .iter()
            .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
            .collect();
        return String::from_utf16(&units).context("invalid UTF-16LE JSON text");
    }

    if input.starts_with(&[0xFE, 0xFF]) {
        let body = &input[2..];
        if body.len() & 1 != 0 {
            bail!("UTF-16BE input has an incomplete trailing code unit");
        }
        let units: Vec<u16> = body
            .as_chunks::<2>()
            .0
            .iter()
            .map(|pair| u16::from_be_bytes([pair[0], pair[1]]))
            .collect();
        return String::from_utf16(&units).context("invalid UTF-16BE JSON text");
    }

    let body = input.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(input);
    String::from_utf8(body.to_vec()).context("input is neither UTF-8 nor BOM-marked UTF-16")
}

fn choice_array(specification: &Value) -> Option<&Vec<Value>> {
    let parts = specification.as_array()?;
    parts.first().and_then(Value::as_array).or_else(|| {
        parts
            .get(1)
            .and_then(Value::as_object)
            .and_then(|metadata| metadata.get("options"))
            .and_then(Value::as_array)
    })
}

pub fn analyze_object_info(input: &[u8], top: usize) -> Result<Value> {
    if input.len() as u64 > MAX_OBJECT_INFO_BYTES {
        bail!("object_info exceeds the 256 MiB safety limit");
    }
    let text = decode_json_text(input)?;
    let parsed: Value =
        serde_json::from_str(&text).context("input is not valid object_info JSON")?;
    let nodes_object = parsed
        .as_object()
        .context("object_info must be a JSON object keyed by node name")?;

    let mut node_rows = Vec::new();
    let mut choice_rows = Vec::new();
    let mut total_choices = 0usize;
    let mut total_node_bytes = 0usize;

    for (node_name, node) in nodes_object {
        let node_bytes = serde_json::to_vec(node)?.len();
        total_node_bytes = total_node_bytes.saturating_add(node_bytes);
        let mut node_choice_count = 0usize;

        if let Some(input_sections) = node.get("input").and_then(Value::as_object) {
            for section_name in ["required", "optional", "hidden"] {
                let Some(inputs) = input_sections.get(section_name).and_then(Value::as_object)
                else {
                    continue;
                };

                for (input_name, specification) in inputs {
                    let Some(choices) = choice_array(specification) else {
                        continue;
                    };

                    let choice_count = choices.len();
                    let choice_bytes = serde_json::to_vec(choices)?.len();
                    node_choice_count += choice_count;
                    total_choices += choice_count;
                    choice_rows.push(json!({
                        "node": node_name,
                        "section": section_name,
                        "input": input_name,
                        "choice_count": choice_count,
                        "serialized_bytes": choice_bytes
                    }));
                }
            }
        }

        node_rows.push(json!({
            "node": node_name,
            "serialized_bytes": node_bytes,
            "input_choice_count": node_choice_count
        }));
    }

    node_rows.sort_by(|a, b| {
        b["serialized_bytes"]
            .as_u64()
            .cmp(&a["serialized_bytes"].as_u64())
    });
    choice_rows.sort_by(|a, b| {
        b["serialized_bytes"]
            .as_u64()
            .cmp(&a["serialized_bytes"].as_u64())
    });

    let top = top.clamp(1, 100);
    node_rows.truncate(top);
    choice_rows.truncate(top);

    Ok(json!({
        "input_bytes": input.len(),
        "node_count": nodes_object.len(),
        "total_node_definition_bytes": total_node_bytes,
        "total_input_choice_count": total_choices,
        "largest_nodes": node_rows,
        "largest_input_choice_lists": choice_rows,
        "notes": [
            "Node sizes are serialized JSON sizes of individual node definitions.",
            "Choice counts include legacy array choices and metadata.options arrays.",
            "Paths and endpoint hostnames are omitted from reports by default.",
            "This is an offline analysis; it does not modify ComfyUI."
        ]
    }))
}

pub fn probe_object_info(url: &str, timeout_secs: u64, top: usize) -> Result<Value> {
    if !(1..=120).contains(&timeout_secs) {
        bail!("timeout must be between 1 and 120 seconds");
    }

    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(timeout_secs))
        .build()
        .context("could not construct HTTP client")?;

    let started = Instant::now();
    let mut response = client
        .get(url)
        .header(reqwest::header::ACCEPT, "application/json")
        .send()
        .with_context(|| format!("request failed for {}", redact_endpoint(url)))?;

    let status = response.status();
    let content_type = response
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .unwrap_or("unknown")
        .to_owned();

    if !status.is_success() {
        bail!(
            "ComfyUI endpoint returned HTTP {} ({})",
            status.as_u16(),
            status.canonical_reason().unwrap_or("unknown status")
        );
    }

    let mut body = Vec::new();
    (&mut response)
        .take(MAX_OBJECT_INFO_BYTES + 1)
        .read_to_end(&mut body)
        .context("could not read object_info response")?;
    if body.len() as u64 > MAX_OBJECT_INFO_BYTES {
        bail!("object_info response exceeds the 256 MiB safety limit");
    }

    let request_elapsed_ms = started.elapsed().as_millis();
    let analysis_started = Instant::now();
    let analysis = analyze_object_info(&body, top)?;
    let analysis_elapsed_ms = analysis_started.elapsed().as_millis();

    Ok(json!({
        "endpoint": redact_endpoint(url),
        "http_status": status.as_u16(),
        "content_type": content_type,
        "response_bytes": body.len(),
        "request_elapsed_ms": request_elapsed_ms,
        "analysis_elapsed_ms": analysis_elapsed_ms,
        "total_elapsed_ms": request_elapsed_ms + analysis_elapsed_ms,
        "analysis": analysis
    }))
}

fn redact_endpoint(url: &str) -> String {
    match url.split_once("://") {
        Some((scheme, _)) => format!("{scheme}://<host>/<path-redacted>"),
        None => "<endpoint-redacted>".to_owned(),
    }
}

#[derive(Debug, Clone)]
struct TimingStats {
    samples_micros: Vec<u128>,
}

impl TimingStats {
    fn new(samples_micros: Vec<u128>) -> Self {
        Self { samples_micros }
    }

    fn as_json(&self) -> Value {
        const P95_MIN_SAMPLES: usize = 40;
        const P99_MIN_SAMPLES: usize = 200;

        let samples = self.samples_micros.clone();
        let mut sorted = samples.clone();
        sorted.sort_unstable();
        let count = sorted.len();
        let sum: u128 = sorted.iter().sum();
        let mean = if count == 0 { 0 } else { sum / count as u128 };
        let p95 = if count >= P95_MIN_SAMPLES {
            json!(quantile(&sorted, 0.95))
        } else {
            Value::Null
        };
        let p99 = if count >= P99_MIN_SAMPLES {
            json!(quantile(&sorted, 0.99))
        } else {
            Value::Null
        };

        json!({
            "rounds": count,
            "min_us": sorted.first().copied().unwrap_or(0),
            "median_us": quantile(&sorted, 0.50),
            "p95_us": p95,
            "p99_us": p99,
            "p95_min_samples": P95_MIN_SAMPLES,
            "p99_min_samples": P99_MIN_SAMPLES,
            "percentile_method": "nearest_rank",
            "max_us": sorted.last().copied().unwrap_or(0),
            "mean_us": mean,
            "samples_us": samples
        })
    }
}

fn quantile(sorted: &[u128], q: f64) -> u128 {
    if sorted.is_empty() {
        return 0;
    }
    let index = ((sorted.len() as f64 * q).ceil() as usize)
        .saturating_sub(1)
        .min(sorted.len() - 1);
    sorted[index]
}

const MAX_BENCH_ROUNDS: usize = 200;
const MAX_WARMUP_ROUNDS: usize = 20;

fn is_synthetic_marker(entry: &fs::DirEntry) -> bool {
    entry.file_name().as_os_str() == std::ffi::OsStr::new(SYNTH_MARKER)
}

fn should_skip_entry(entry: &fs::DirEntry, has_synthetic_marker: bool) -> bool {
    has_synthetic_marker && is_synthetic_marker(entry)
}

fn count_entries(path: &Path, has_synthetic_marker: bool) -> Result<usize> {
    let mut count = 0usize;
    for entry in
        fs::read_dir(path).with_context(|| format!("cannot enumerate {}", path.display()))?
    {
        let entry = entry?;
        if !should_skip_entry(&entry, has_synthetic_marker) {
            count += 1;
        }
    }
    Ok(count)
}

fn count_file_types(path: &Path, has_synthetic_marker: bool) -> Result<(usize, usize, usize)> {
    let mut entries = 0usize;
    let mut files = 0usize;
    let mut directories = 0usize;
    for entry in
        fs::read_dir(path).with_context(|| format!("cannot enumerate {}", path.display()))?
    {
        let entry = entry?;
        if should_skip_entry(&entry, has_synthetic_marker) {
            continue;
        }
        entries += 1;
        let kind = entry.file_type()?;
        if kind.is_file() {
            files += 1;
        } else if kind.is_dir() {
            directories += 1;
        }
    }
    Ok((entries, files, directories))
}

fn count_metadata(path: &Path, has_synthetic_marker: bool) -> Result<(usize, usize, usize)> {
    let mut entries = 0usize;
    let mut files = 0usize;
    let mut directories = 0usize;
    for entry in
        fs::read_dir(path).with_context(|| format!("cannot enumerate {}", path.display()))?
    {
        let entry = entry?;
        if should_skip_entry(&entry, has_synthetic_marker) {
            continue;
        }
        entries += 1;
        let metadata = entry.metadata()?;
        if metadata.is_file() {
            files += 1;
        } else if metadata.is_dir() {
            directories += 1;
        }
    }
    Ok((entries, files, directories))
}

/// Backwards-compatible benchmark entry point without explicit warm-up passes.
pub fn benchmark_dir(path: &Path, rounds: usize) -> Result<Value> {
    benchmark_dir_with_options(path, rounds, 0)
}

/// Benchmark a flat directory with unmeasured warm-up passes and rotating measurement order.
pub fn benchmark_dir_with_options(
    path: &Path,
    rounds: usize,
    warmup_rounds: usize,
) -> Result<Value> {
    if !(1..=MAX_BENCH_ROUNDS).contains(&rounds) {
        bail!("rounds must be between 1 and {MAX_BENCH_ROUNDS}");
    }
    if warmup_rounds > MAX_WARMUP_ROUNDS {
        bail!("warmup_rounds must be between 0 and {MAX_WARMUP_ROUNDS}");
    }
    if !path.is_dir() {
        bail!("{} is not a directory", path.display());
    }

    let has_synthetic_marker = path.join(SYNTH_MARKER).is_file();
    let warmup_started = Instant::now();

    // Each warm-up cycle exercises all three operations. Rotate the first operation
    // so that one method does not always receive the same cache state.
    for warmup in 0..warmup_rounds {
        for offset in 0..3 {
            match (warmup + offset) % 3 {
                0 => {
                    let _ = count_entries(path, has_synthetic_marker)?;
                }
                1 => {
                    let _ = count_file_types(path, has_synthetic_marker)?;
                }
                _ => {
                    let _ = count_metadata(path, has_synthetic_marker)?;
                }
            }
        }
    }
    let warmup_elapsed_ms = warmup_started.elapsed().as_millis();

    let measurement_started = Instant::now();
    let mut enumerate_samples = Vec::with_capacity(rounds);
    let mut file_type_samples = Vec::with_capacity(rounds);
    let mut metadata_samples = Vec::with_capacity(rounds);
    let mut final_counts = (0usize, 0usize, 0usize);

    for round in 0..rounds {
        let mut enumeration_count = None;
        let mut file_type_counts = None;
        let mut metadata_counts = None;

        // Rotate the starting operation on every measured round to reduce fixed-order bias.
        for offset in 0..3 {
            match (round + offset) % 3 {
                0 => {
                    let started = Instant::now();
                    enumeration_count = Some(count_entries(path, has_synthetic_marker)?);
                    enumerate_samples.push(started.elapsed().as_micros());
                }
                1 => {
                    let started = Instant::now();
                    file_type_counts = Some(count_file_types(path, has_synthetic_marker)?);
                    file_type_samples.push(started.elapsed().as_micros());
                }
                _ => {
                    let started = Instant::now();
                    metadata_counts = Some(count_metadata(path, has_synthetic_marker)?);
                    metadata_samples.push(started.elapsed().as_micros());
                }
            }
        }

        let enumerated = enumeration_count.expect("each round measures read_dir");
        let by_file_type = file_type_counts.expect("each round measures file_type");
        let by_metadata = metadata_counts.expect("each round measures metadata");
        if enumerated != by_file_type.0
            || by_file_type.0 != by_metadata.0
            || by_file_type.1 != by_metadata.1
            || by_file_type.2 != by_metadata.2
        {
            bail!(
                "directory changed during benchmark: read_dir counted {enumerated} entries, file_type counted {} entries ({} files, {} directories), metadata counted {} entries ({} files, {} directories)",
                by_file_type.0,
                by_file_type.1,
                by_file_type.2,
                by_metadata.0,
                by_metadata.1,
                by_metadata.2
            );
        }
        final_counts = (enumerated, by_file_type.1, by_file_type.2);
    }

    let measurement_elapsed_ms = measurement_started.elapsed().as_millis();
    let label = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("<directory>");

    Ok(json!({
        "path_label": label,
        "path_redacted": true,
        "platform": std::env::consts::OS,
        "architecture": std::env::consts::ARCH,
        "filesystem": fs_info::filesystem_info(path),
        "recursive": false,
        "entry_count": final_counts.0,
        "file_count": final_counts.1,
        "directory_count": final_counts.2,
        "rounds": rounds,
        "warmup_rounds": warmup_rounds,
        "cache_mode": "os_managed_not_flushed",
        "measurement_order": "rotating_start_per_round",
        "warmup_elapsed_ms": warmup_elapsed_ms,
        "measurement_elapsed_ms": measurement_elapsed_ms,
        "measurements": {
            "read_dir_only": TimingStats::new(enumerate_samples).as_json(),
            "read_dir_plus_file_type": TimingStats::new(file_type_samples).as_json(),
            "read_dir_plus_metadata": TimingStats::new(metadata_samples).as_json()
        },
        "notes": [
            "Scans only the immediate directory, matching ComfyUI's flat input-file dropdown behavior.",
            "The target directory is read-only; no files are created, changed, or deleted.",
            "Warm-up passes are unmeasured and attempt to stabilize caches; the operating system still controls cache state.",
            "The three measurement methods rotate their starting order each round to reduce fixed-order bias.",
            "p95 is shown only with at least 40 samples and p99 only with at least 200 samples; this is a display guard, not a statistical confidence guarantee.",
            "Filesystem type is detected from Linux mount information when available; mount points and mount sources are never included.",
            "Absolute paths are intentionally omitted from the report.",
            "The tool's own synthetic ownership marker is excluded from counts when present."
        ]
    }))
}

pub fn create_synthetic_dir(
    path: &Path,
    files: usize,
    directories: usize,
    bytes_per_file: usize,
) -> Result<Value> {
    if !(1..=200_000).contains(&files) {
        bail!("files must be between 1 and 200000");
    }
    if directories > 10_000 {
        bail!("directories must be between 0 and 10000");
    }
    if bytes_per_file > 4096 {
        bail!("bytes_per_file must be between 0 and 4096");
    }
    if path.exists() {
        bail!(
            "refusing to overwrite existing path {}; choose a new empty directory",
            path.display()
        );
    }
    let parent = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty());
    let parent = parent.unwrap_or_else(|| Path::new("."));
    if !parent.is_dir() {
        bail!("parent directory {} does not exist", parent.display());
    }

    fs::create_dir(path).with_context(|| format!("could not create {}", path.display()))?;
    let marker_path = path.join(SYNTH_MARKER);
    fs::write(&marker_path, SYNTH_MARKER_CONTENT)
        .context("could not write synthetic ownership marker")?;

    let mut bucket_paths = Vec::with_capacity(directories);
    for index in 0..directories {
        let bucket = path.join(format!("bucket_{index:05}"));
        fs::create_dir(&bucket)?;
        bucket_paths.push(bucket);
    }

    let payload = vec![b'X'; bytes_per_file];
    for index in 0..files {
        let parent = if directories == 0 {
            path
        } else {
            &bucket_paths[index % directories]
        };
        let file_path = parent.join(format!("synthetic_{index:06}.png"));
        let mut file = fs::File::create(file_path)?;
        if !payload.is_empty() {
            file.write_all(&payload)?;
        }
    }

    Ok(json!({
        "path_label": path.file_name().and_then(|name| name.to_str()).unwrap_or("<synthetic>"),
        "path_redacted": true,
        "files_created": files,
        "directories_created": directories,
        "bytes_per_file": bytes_per_file,
        "marker_file": SYNTH_MARKER,
        "notes": [
            "Created only inside a new directory; existing paths are never overwritten.",
            "Files are synthetic placeholders and are not valid image assets.",
            "Use bench-dir against this directory to benchmark filesystem metadata operations.",
            "Use clean-synth --confirm to remove this directory after checking its marker."
        ]
    }))
}

pub fn clean_synthetic_dir(path: &Path, confirmed: bool) -> Result<()> {
    if !confirmed {
        bail!("deletion requires the explicit --confirm flag");
    }
    let metadata = fs::symlink_metadata(path)
        .with_context(|| format!("could not inspect {}", path.display()))?;
    if !metadata.is_dir() || metadata.file_type().is_symlink() {
        bail!("refusing to remove a path that is not a real directory");
    }
    let canonical = path.canonicalize()?;
    if canonical.parent().is_none() {
        bail!("refusing to remove a filesystem root");
    }
    let marker = fs::read_to_string(canonical.join(SYNTH_MARKER))
        .context("synthetic ownership marker is missing; refusing to delete")?;
    if marker != SYNTH_MARKER_CONTENT {
        bail!("synthetic ownership marker does not match; refusing to delete");
    }
    fs::remove_dir_all(&canonical)
        .with_context(|| format!("could not remove {}", canonical.display()))?;
    Ok(())
}

fn html_escape(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

fn format_bytes(value: u64) -> String {
    const UNITS: [&str; 4] = ["B", "KiB", "MiB", "GiB"];
    let mut size = value as f64;
    let mut unit = 0usize;
    while size >= 1024.0 && unit < UNITS.len() - 1 {
        size /= 1024.0;
        unit += 1;
    }
    format!("{size:.2} {}", UNITS[unit])
}

pub fn render_html_report(envelope: &Value) -> String {
    let command = envelope["command"].as_str().unwrap_or("report");
    let version = envelope["version"].as_str().unwrap_or("unknown");
    let result = &envelope["result"];
    let analysis = result.get("analysis").unwrap_or(result);
    let mut html = String::new();

    html.push_str("<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\">");
    html.push_str("<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">");
    html.push_str("<title>ComfyUI Catalog Doctor report</title><style>");
    html.push_str("body{font:15px/1.55 system-ui,sans-serif;max-width:1100px;margin:36px auto;padding:0 20px;color:#20242a;background:#f7f8fa}h1,h2{line-height:1.2}h1{font-size:28px}.muted{color:#68717d}.cards{display:flex;flex-wrap:wrap;gap:12px;margin:20px 0}.card{background:white;border:1px solid #dfe3e8;border-radius:10px;padding:14px 18px;min-width:150px}.value{font-size:24px;font-weight:700}table{border-collapse:collapse;width:100%;background:white;margin:12px 0 24px}th,td{padding:9px 11px;border-bottom:1px solid #e5e8ec;text-align:left;overflow-wrap:anywhere}th{background:#eef1f4}pre{white-space:pre-wrap;overflow-wrap:anywhere;background:#fff;border:1px solid #dfe3e8;border-radius:8px;padding:16px;font-size:12px}section{margin-top:28px}footer{margin-top:36px;color:#68717d;font-size:13px}");
    html.push_str("</style></head><body>");
    html.push_str("<h1>ComfyUI Catalog Doctor</h1>");
    html.push_str(&format!(
        "<p class=\"muted\">Command: {} · Version: {}</p>",
        html_escape(command),
        html_escape(version)
    ));

    let node_count = analysis["node_count"].as_u64();
    let choice_count = analysis["total_input_choice_count"].as_u64();
    let input_bytes = analysis["input_bytes"]
        .as_u64()
        .or_else(|| result["response_bytes"].as_u64());
    if node_count.is_some() || choice_count.is_some() || input_bytes.is_some() {
        html.push_str("<div class=\"cards\">");
        if let Some(value) = node_count {
            html.push_str(&format!(
                "<div class=\"card\"><div class=\"value\">{value}</div><div>Node definitions</div></div>"
            ));
        }
        if let Some(value) = choice_count {
            html.push_str(&format!(
                "<div class=\"card\"><div class=\"value\">{value}</div><div>Input choices</div></div>"
            ));
        }
        if let Some(value) = input_bytes {
            html.push_str(&format!(
                "<div class=\"card\"><div class=\"value\">{}</div><div>JSON payload</div></div>",
                format_bytes(value)
            ));
        }
        html.push_str("</div>");
    }

    if let Some(nodes) = analysis["largest_nodes"].as_array() {
        html.push_str("<section><h2>Largest node definitions</h2><table><thead><tr><th>Node</th><th>Serialized size</th><th>Choice count</th></tr></thead><tbody>");
        for node in nodes {
            let name = node["node"].as_str().unwrap_or("unknown");
            let bytes = node["serialized_bytes"].as_u64().unwrap_or(0);
            let choices = node["input_choice_count"].as_u64().unwrap_or(0);
            html.push_str(&format!(
                "<tr><td>{}</td><td>{}</td><td>{choices}</td></tr>",
                html_escape(name),
                format_bytes(bytes)
            ));
        }
        html.push_str("</tbody></table></section>");
    }

    if let Some(choices) = analysis["largest_input_choice_lists"].as_array() {
        html.push_str("<section><h2>Largest input-choice lists</h2><table><thead><tr><th>Node</th><th>Input</th><th>Choices</th><th>Serialized size</th></tr></thead><tbody>");
        for row in choices {
            let node = row["node"].as_str().unwrap_or("unknown");
            let input = row["input"].as_str().unwrap_or("unknown");
            let count = row["choice_count"].as_u64().unwrap_or(0);
            let bytes = row["serialized_bytes"].as_u64().unwrap_or(0);
            html.push_str(&format!(
                "<tr><td>{}</td><td>{}</td><td>{count}</td><td>{}</td></tr>",
                html_escape(node),
                html_escape(input),
                format_bytes(bytes)
            ));
        }
        html.push_str("</tbody></table></section>");
    }

    if let Some(filesystem) = result["filesystem"].as_object() {
        let filesystem_type = filesystem
            .get("type")
            .and_then(Value::as_str)
            .unwrap_or("unavailable");
        let filesystem_class = filesystem
            .get("class")
            .and_then(Value::as_str)
            .unwrap_or("unknown");
        let rounds = result["rounds"].as_u64().unwrap_or(0);
        let warmup_rounds = result["warmup_rounds"].as_u64().unwrap_or(0);
        html.push_str(&format!(
            "<p class=\"muted\">Filesystem: {} ({}) · Warm-up cycles: {} · Measured rounds: {} · Cache state: OS-managed, not flushed</p>",
            html_escape(filesystem_type),
            html_escape(filesystem_class),
            warmup_rounds,
            rounds
        ));
    }

    if let Some(measurements) = result["measurements"].as_object() {
        html.push_str("<section><h2>Directory benchmark</h2><table><thead><tr><th>Method</th><th>Median</th><th>p95 (≥40)</th><th>p99 (≥200)</th><th>Rounds</th></tr></thead><tbody>");
        for (name, stats) in measurements {
            let p95 = stats["p95_us"]
                .as_u64()
                .map(|value| format!("{value} µs"))
                .unwrap_or_else(|| {
                    format!(
                        "n/a (need {} samples)",
                        stats["p95_min_samples"].as_u64().unwrap_or(0)
                    )
                });
            let p99 = stats["p99_us"]
                .as_u64()
                .map(|value| format!("{value} µs"))
                .unwrap_or_else(|| {
                    format!(
                        "n/a (need {} samples)",
                        stats["p99_min_samples"].as_u64().unwrap_or(0)
                    )
                });
            html.push_str(&format!(
                "<tr><td>{}</td><td>{} µs</td><td>{}</td><td>{}</td><td>{}</td></tr>",
                html_escape(name),
                stats["median_us"].as_u64().unwrap_or(0),
                p95,
                p99,
                stats["rounds"].as_u64().unwrap_or(0)
            ));
        }
        html.push_str("</tbody></table></section>");
    }

    if let Some(changes) = result["changed_nodes"].as_array() {
        html.push_str("<section><h2>Catalog changes</h2><p>");
        for key in [
            "added",
            "removed",
            "modified",
            "unchanged",
            "omitted_changed_nodes",
        ] {
            html.push_str(&format!(
                "{}: {} &nbsp; ",
                key,
                result[key].as_u64().unwrap_or(0)
            ));
        }
        html.push_str("</p><table><thead><tr><th>Node</th><th>Status</th><th>Byte delta</th><th>Choice delta</th></tr></thead><tbody>");
        for row in changes {
            html.push_str(&format!(
                "<tr><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>",
                html_escape(row["node"].as_str().unwrap_or("")),
                html_escape(row["status"].as_str().unwrap_or("")),
                row["delta_bytes"].as_i64().unwrap_or(0),
                row["delta_choices"].as_i64().unwrap_or(0)
            ));
        }
        html.push_str("</tbody></table></section>");
    }

    if let Some(unlisted) = result["unlisted_types"].as_array() {
        html.push_str(&format!("<section><h2>Workflow node-type coverage</h2><p>Listed instances: {} · Unlisted instances: {}</p><p>Unlisted UI-only nodes may be valid. This is not an execution validation.</p><table><thead><tr><th>Type absent from catalog</th><th>Instances</th></tr></thead><tbody>",
            result["listed_instances"].as_u64().unwrap_or(0),
            result["unlisted_instances"].as_u64().unwrap_or(0)));
        for row in unlisted {
            html.push_str(&format!(
                "<tr><td>{}</td><td>{}</td></tr>",
                html_escape(row["node_type"].as_str().unwrap_or("")),
                row["instances"].as_u64().unwrap_or(0)
            ));
        }
        html.push_str("</tbody></table></section>");
    }

    let raw_json = serde_json::to_string_pretty(envelope).unwrap_or_else(|_| "{}".to_owned());
    html.push_str("<section><h2>Raw JSON report</h2><details><summary>Show machine-readable report</summary><pre>");
    html.push_str(&html_escape(&raw_json));
    html.push_str("</pre></details></section>");
    html.push_str("<footer>Generated locally by ComfyUI Catalog Doctor. No report data is uploaded automatically.</footer>");
    html.push_str("</body></html>");
    html
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;
    use std::thread;

    #[test]
    fn analyzes_node_sizes_and_choice_counts() {
        let input = br#"{
            "LoadImage": {
                "input": {
                    "required": {
                        "image": [["a.png", "b.png", "c.png"], {"image_upload": true}]
                    }
                }
            },
            "EmptyNode": {"input": {"required": {"width": ["INT", {"default": 512}]}}
            }
        }"#;

        let report = analyze_object_info(input, 10).expect("analysis should work");
        assert_eq!(report["node_count"], 2);
        assert_eq!(report["total_input_choice_count"], 3);
        assert_eq!(report["largest_input_choice_lists"][0]["choice_count"], 3);
    }

    #[test]
    fn detects_metadata_options_for_dynamic_combo_inputs() {
        let input = br#"{
            "DynamicNode": {
                "input": {
                    "required": {
                        "model": ["COMFY_DYNAMICCOMBO_V3", {
                            "options": [{"key": "A"}, {"key": "B"}, {"key": "C"}]
                        }]
                    }
                }
            }
        }"#;
        let report = analyze_object_info(input, 10).expect("analysis should work");
        assert_eq!(report["total_input_choice_count"], 3);
    }

    #[test]
    fn supports_utf16le_and_utf16be_bom() {
        let utf8 = br#"{"Node": {"input": {"required": {}}}}"#;
        let text = std::str::from_utf8(utf8).unwrap();
        let mut le = vec![0xFF, 0xFE];
        for unit in text.encode_utf16() {
            le.extend_from_slice(&unit.to_le_bytes());
        }
        let mut be = vec![0xFE, 0xFF];
        for unit in text.encode_utf16() {
            be.extend_from_slice(&unit.to_be_bytes());
        }
        assert_eq!(analyze_object_info(&le, 10).unwrap()["node_count"], 1);
        assert_eq!(analyze_object_info(&be, 10).unwrap()["node_count"], 1);
    }

    #[test]
    fn rejects_non_object_json() {
        let error = analyze_object_info(br#"["not", "an", "object"]"#, 10)
            .expect_err("array should be rejected");
        assert!(error.to_string().contains("JSON object"));
    }

    #[test]
    fn benchmarks_a_temporary_directory_without_mutating_it() {
        let unique = format!("ccd-test-{}", now_unix_seconds());
        let root = std::env::temp_dir().join(unique);
        fs::create_dir(&root).expect("create test directory");
        let mut file = fs::File::create(root.join("one.png")).expect("create file");
        file.write_all(b"fixture").expect("write fixture");
        fs::create_dir(root.join("nested")).expect("create nested directory");

        let report = benchmark_dir(&root, 2).expect("benchmark should work");
        assert_eq!(report["entry_count"], 2);
        assert_eq!(report["file_count"], 1);
        assert_eq!(report["directory_count"], 1);
        assert_eq!(report["measurements"]["read_dir_only"]["rounds"], 2);
        assert!(report["measurements"]["read_dir_only"]["p95_us"].is_null());
        assert!(report["measurements"]["read_dir_only"]["p99_us"].is_null());
        assert_eq!(report["warmup_rounds"], 0);
        assert!(report["filesystem"]["class"].is_string());
        assert_eq!(report["path_redacted"], true);
        assert!(root.join("one.png").exists());

        fs::remove_dir_all(&root).expect("remove test directory");
    }

    #[test]
    fn benchmarks_with_unmeasured_warmups_and_rotating_order() {
        let unique = format!("ccd-warmup-test-{}", now_unix_seconds());
        let root = std::env::temp_dir().join(unique);
        fs::create_dir(&root).expect("create test directory");
        fs::write(root.join("one.png"), b"fixture").expect("create fixture");

        let report = benchmark_dir_with_options(&root, 3, 2).expect("benchmark should work");
        assert_eq!(report["rounds"], 3);
        assert_eq!(report["warmup_rounds"], 2);
        assert_eq!(report["cache_mode"], "os_managed_not_flushed");
        assert_eq!(report["measurement_order"], "rotating_start_per_round");
        assert_eq!(
            report["measurements"]["read_dir_only"]["samples_us"]
                .as_array()
                .unwrap()
                .len(),
            3
        );
        assert!(report["measurements"]["read_dir_only"]["p95_us"].is_null());
        assert!(root.join("one.png").exists());

        fs::remove_dir_all(&root).expect("remove test directory");
    }

    #[test]
    fn withholds_percentiles_until_the_minimum_sample_count() {
        let small = TimingStats::new(vec![1; 39]).as_json();
        assert!(small["p95_us"].is_null());
        assert!(small["p99_us"].is_null());

        let p95 = TimingStats::new(vec![1; 40]).as_json();
        assert!(p95["p95_us"].is_number());
        assert!(p95["p99_us"].is_null());

        let p99 = TimingStats::new(vec![1; 200]).as_json();
        assert!(p99["p99_us"].is_number());
        assert_eq!(p99["samples_us"].as_array().unwrap().len(), 200);
    }

    #[test]
    fn rejects_invalid_round_counts() {
        let root = std::env::temp_dir();
        assert!(benchmark_dir(&root, 0).is_err());
        assert!(benchmark_dir(&root, MAX_BENCH_ROUNDS + 1).is_err());
        assert!(benchmark_dir_with_options(&root, 1, MAX_WARMUP_ROUNDS + 1).is_err());
    }

    #[test]
    fn rejects_invalid_utf16_with_odd_byte_count() {
        let error = decode_json_text(&[0xFF, 0xFE, 0x7B]).expect_err("odd byte count");
        assert!(error.to_string().contains("incomplete trailing code unit"));
    }

    #[test]
    fn redacts_endpoint_host_and_path() {
        assert_eq!(
            redact_endpoint("http://192.0.2.1:8188/object_info?secret=1"),
            "http://<host>/<path-redacted>"
        );
    }

    #[test]
    fn probes_a_local_http_endpoint_and_redacts_its_address() {
        use std::io::{Read as _, Write as _};

        let listener = TcpListener::bind("127.0.0.1:0").expect("bind local test server");
        let address = listener.local_addr().unwrap();
        let body = r#"{"TestNode":{"input":{"required":{"mode":[["one","two"]]}}}}"#;
        let response = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            body.len(),
            body
        );
        let server = thread::spawn(move || {
            let (mut stream, _) = listener.accept().expect("accept client");
            let mut request = [0u8; 2048];
            let _ = stream.read(&mut request).expect("read request");
            stream
                .write_all(response.as_bytes())
                .expect("write response");
        });

        let url = format!("http://{address}/object_info?token=do-not-leak");
        let report = probe_object_info(&url, 5, 10).expect("probe should work");
        server.join().expect("server thread should finish");
        assert_eq!(report["http_status"], 200);
        assert!(report["request_elapsed_ms"].is_number());
        assert!(report["analysis_elapsed_ms"].is_number());
        assert!(report["total_elapsed_ms"].is_number());
        assert_eq!(report["analysis"]["node_count"], 1);
        assert_eq!(report["analysis"]["total_input_choice_count"], 2);
        assert_eq!(report["endpoint"], "http://<host>/<path-redacted>");
    }

    #[test]
    fn creates_synthetic_files_only_in_a_new_directory_and_cleans_with_marker() {
        let unique = format!("ccd-synth-test-{}", now_unix_seconds());
        let root = std::env::temp_dir().join(unique);
        fs::create_dir(&root).expect("create parent");
        let target = root.join("synthetic");

        let report = create_synthetic_dir(&target, 12, 0, 4).expect("create synthetic tree");
        assert_eq!(report["files_created"], 12);
        assert_eq!(report["directories_created"], 0);
        assert!(target.join(SYNTH_MARKER).exists());

        let benchmark = benchmark_dir(&target, 1).expect("benchmark root directory");
        assert_eq!(benchmark["file_count"], 12);
        assert_eq!(benchmark["entry_count"], 12);

        assert!(clean_synthetic_dir(&target, false).is_err());
        clean_synthetic_dir(&target, true).expect("clean marked synthetic directory");
        assert!(!target.exists());
        fs::remove_dir_all(root).expect("remove test parent");
    }

    #[test]
    fn refuses_to_overwrite_or_clean_unmarked_directories() {
        let unique = format!("ccd-synth-guard-{}", now_unix_seconds());
        let root = std::env::temp_dir().join(unique);
        fs::create_dir(&root).expect("create user directory");
        assert!(create_synthetic_dir(&root, 1, 0, 0).is_err());
        assert!(clean_synthetic_dir(&root, true).is_err());
        assert!(root.exists());
        fs::remove_dir_all(root).expect("remove test directory");
    }

    #[test]
    fn html_benchmark_report_shows_filesystem_and_unavailable_percentiles() {
        let stats = TimingStats::new(vec![10, 20]).as_json();
        let report = json!({
            "tool": "ComfyUI Catalog Doctor",
            "version": "0.6.0",
            "command": "bench-dir",
            "result": {
                "filesystem": {"type": "btrfs", "class": "local"},
                "rounds": 2,
                "warmup_rounds": 3,
                "measurements": {"read_dir_only": stats}
            }
        });
        let html = render_html_report(&report);
        assert!(html.contains("btrfs (local)"));
        assert!(html.contains("n/a (need 40 samples)"));
        assert!(html.contains("n/a (need 200 samples)"));
    }

    #[test]
    fn renders_a_self_contained_html_report() {
        let report = json!({
            "tool": "ComfyUI Catalog Doctor",
            "version": "0.3.0",
            "command": "analyze",
            "result": {
                "node_count": 1,
                "input_bytes": 1024,
                "total_input_choice_count": 2,
                "largest_nodes": [{"node": "<unsafe>", "serialized_bytes": 100, "input_choice_count": 2}],
                "largest_input_choice_lists": []
            }
        });
        let html = render_html_report(&report);
        assert!(html.contains("<!doctype html>"));
        assert!(html.contains("&lt;unsafe&gt;"));
        assert!(!html.contains("<unsafe>"));
    }
}
