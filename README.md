# ComfyUI Catalog Doctor

A local-first Rust CLI for diagnosing ComfyUI catalog size and input-directory filesystem costs.

**Status:** experimental prototype, v0.6.0 development. Not affiliated with or endorsed by Comfy-Org, OpenAI, or any ComfyUI extension author.

## Why this exists

ComfyUI users have reported slow `/object_info` responses and input-directory enumeration costs when directories contain thousands of files. This tool helps separate two questions:

1. Is the node catalog itself large, and which node definitions or input-choice lists dominate it?
2. How expensive is listing a ComfyUI input directory on this machine or mounted filesystem?

The tool is read-only when inspecting existing files and does not install, patch, or modify ComfyUI.

## Features

- Analyze saved `/object_info` JSON (UTF-8, UTF-8 BOM, UTF-16LE BOM, UTF-16BE BOM).
- Probe a live HTTP or HTTPS `/object_info` endpoint.
- Rank the largest node definitions and input-choice arrays.
- Compare two catalog snapshots and identify added, removed, and modified node definitions.
- Check workflow node-type coverage against a saved catalog (not full graph validation).
- Benchmark flat directory enumeration, `DirEntry::file_type`, and per-entry metadata calls with unmeasured warm-ups and rotating measurement order.
- Report filesystem types on Linux and Windows (including remote Windows drives) without exposing mount points or server names; retain raw timing samples and withhold high percentiles below minimum sample counts.
- Generate flat synthetic `.png` placeholder files for repeatable tests.
- Export machine-readable JSON and self-contained HTML reports.
- Redact absolute paths and endpoint hosts in generated reports.
- Require a matching ownership marker and `--confirm` before deleting synthetic test directories.

## Build

Requires a current stable Rust toolchain.

```powershell
cargo fmt --all -- --check
cargo test --all-targets
cargo clippy --all-targets -- -D warnings
cargo build --release
```

The executable is written to `target/release/comfyui-catalog-doctor.exe` on Windows and `target/release/comfyui-catalog-doctor` on Linux/macOS.

## Usage

### Check workflow node-type coverage

```sh
comfyui-catalog-doctor check-workflow --catalog object_info.json --workflow workflow.json --html coverage.html
```

Supports exported UI workflows and API prompts. Lists node-type names not present in the saved server catalog and their counts, without copying widget or prompt values. UI-only nodes and subgraph wrappers may legitimately be absent; nested subgraphs are not expanded. This is a coverage check, not execution validation or a plugin installer.

### Compare catalogs before and after a plugin update

```sh
comfyui-catalog-doctor compare --before old.json --after new.json --top 100 --html changes.html
```

Reports added, removed, modified and unchanged node definitions, including equal-size edits, with byte and choice deltas. The totals cover all nodes; the row limit only affects the details. No raw option values or input paths are included. Node names can still be sensitive.

### Analyze a saved ComfyUI catalog

```powershell
comfyui-catalog-doctor analyze --input "C:\ComfyUI\object_info.json" --top 20 --output catalog-report.json --html catalog-report.html
```

### Probe a live ComfyUI instance

```powershell
comfyui-catalog-doctor probe --url "http://127.0.0.1:8188/object_info" --timeout 30 --output live-probe.json --html live-probe.html
```

The probe reports request/body-read time separately from local JSON analysis time. The URL host and path are redacted in the report. The endpoint is not contacted unless this command is explicitly run.

### Benchmark an existing input directory (read-only)

```powershell
comfyui-catalog-doctor bench-dir --path "C:\ComfyUI\input" --rounds 40 --warmup-rounds 3 --output input-benchmark.json --html input-benchmark.html
```

This benchmark scans only the immediate directory, matching the flat file-listing behavior relevant to ComfyUI input dropdowns. It does not recurse into subdirectories and does not modify the directory. Each warm-up cycle runs all three operations but is excluded from the measured samples. The first operation rotates between measured rounds to reduce fixed-order bias. The operating system controls cache state; the tool never flushes caches. On Linux, the report detects the filesystem type from mount information (for example, `btrfs`, `cifs`, or `nfs`). On Windows, it uses volume information and distinguishes remote drives from local volumes. Mount points, server names, volume labels, and mount sources are never included. macOS filesystem identification is not implemented yet. p95 is shown only with 40 or more samples and p99 only with 200 or more; these are display guards, not confidence intervals.

### Create a synthetic flat directory

```powershell
comfyui-catalog-doctor synth --path ".\comfyui-input-5408" --files 5408 --dirs 0
```

Then benchmark and clean it:

```powershell
comfyui-catalog-doctor bench-dir --path ".\comfyui-input-5408" --rounds 40 --warmup-rounds 3
comfyui-catalog-doctor clean-synth --path ".\comfyui-input-5408" --confirm
```

The synthetic files are zero-byte placeholders named `.png`; they are not valid images and must not be used in workflows. The `synth` command refuses to overwrite an existing path. The cleanup command refuses to delete a directory without the exact tool ownership marker and explicit `--confirm`.

## Report privacy

- Existing directory scans are read-only.
- JSON and HTML reports omit absolute directory paths.
- Probe reports redact endpoint host and path.
- No report is uploaded automatically.
- Reports can still contain node names and choice counts from the supplied ComfyUI catalog. Review a report before sharing it publicly.
- The probe refuses response bodies larger than 256 MiB.

## Current limitations

- Directory benchmarks are flat, not recursive.
- Results are affected by operating-system cache state, storage type, mount options, antivirus scanning, and concurrent I/O. Warm-up passes are best-effort; cold-cache testing is not implemented.
- The current benchmark compares enumeration and metadata APIs; it does not claim that one API is universally faster.
- Local NAS Btrfs and Windows NTFS baselines have been recorded, including a real Windows ComfyUI input scan. SMB/NFS mounts remain untested.
- Live probing currently expects an endpoint that can be accessed without an additional authentication header.
- Catalog size estimates are based on serialized JSON node definitions and recognized choice arrays; they are diagnostic estimates, not frontend memory measurements.
- `check-workflow` checks node-type presence only. It does not validate graph links, required inputs, widget slots, combo values, model files, or nested subgraphs.

## Test results

See [docs/TEST_RESULTS.md](docs/TEST_RESULTS.md) for v0.5.0/v0.6.0-development CI, Windows NTFS and NAS Btrfs measurements, and their limitations. Local filesystem results are not SMB/NFS measurements.

## Development and roadmap

- [CHANGELOG.md](CHANGELOG.md) — release history.
- [docs/ROADMAP.md](docs/ROADMAP.md) — reference-project review, scope boundaries, and prioritized roadmap.
- [docs/RESEARCH_NOTES.md](docs/RESEARCH_NOTES.md) — original problem research.
- [CONTRIBUTING.md](CONTRIBUTING.md) — contribution guidance.

## License

MIT. See [LICENSE](LICENSE).
