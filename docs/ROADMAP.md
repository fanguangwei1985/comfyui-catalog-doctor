# Project roadmap and reference review

Last reviewed: 2026-12-15  
Current project version: v0.6.0 (development; not released)

## Positioning

ComfyUI Catalog Doctor is a **local-first diagnostic and reproducible storage-benchmark tool**. It should complement ComfyUI's own CLI and Manager, not become another installer, updater, workflow runner, or GPU benchmark dashboard.

Its strongest independent value is to explain:
- why a saved or live `/object_info` catalog is large;
- how directory enumeration and metadata operations behave on local and mounted filesystems;
- how a ComfyUI environment changed between two captures;
- what a report can prove, and what it cannot.

The tool remains read-only when inspecting existing installations. Any future write operation must be explicit, narrowly scoped, and separately confirmed.

## Reference projects

The following are upstream projects reviewed on 2026-12-15. Their features are reference points, not claims that Catalog Doctor already implements them.

| Project | Existing strengths | What we should learn | What we should not duplicate |
|---|---|---|---|
| [Comfy-Org/comfy-cli](https://github.com/Comfy-Org/comfy-cli) | Workflow validation against live or saved `object_info`; UI-to-API conversion; graph/input/enum checks; workflow model-asset checks; structured JSON output; node dependency commands. | Clear validation findings, stable machine-readable output, model-file preflight, explicit local/offline catalog selection. | Full ComfyUI installation, launch, update, cloud execution, and node-management surface. |
| [Comfy-Org/workflow_templates](https://github.com/Comfy-Org/workflow_templates/tree/main/scripts/comfyui_node_compat) | Schema-aware compatibility checks for missing/deprecated nodes, missing inputs, invalid combo values, widget type and slot drift, dynamic inputs, and subgraphs; separates static checks from live-schema checks. | Severity tiers, node/input-specific findings, representative fixtures, subgraph-aware tests, and CI reports. | Claiming full UI workflow validation from a simple node-name lookup. |
| [Comfy-Org/ComfyUI-Manager](https://github.com/Comfy-Org/ComfyUI-Manager) | Custom-node inventory, enabled/disabled state, install metadata, snapshots, and snapshot restore through `cm-cli`. | Read-only environment snapshots and diffs that identify changed node repositories and revisions. | Installing, updating, enabling, disabling, repairing, or restoring packages. Manager remains the authority for those actions. |
| [Comfy-Org/comfyui-benchmark](https://github.com/Comfy-Org/comfyui-benchmark) | Workflow operation timelines, iteration timing, and optional RAM/VRAM/GPU-utilization/power sampling with multi-run visualization. | Benchmark metadata, comparable runs, clear separation of workload time and measurement overhead. | Turning Catalog Doctor into another GPU/workflow inference benchmark. Our focus is storage and catalog diagnostics. |
| [Comfy-Org/comfy-mcp](https://github.com/Comfy-Org/comfy-mcp) | Agent-facing wrappers around Comfy CLI validation and node-dependency inspection, with structured results and read-only preflight flows. | A stable report contract that an MCP or agent can consume later. | Making MCP a required dependency for the standalone CLI. |

## v0.5.0 baseline

Implemented:
- Saved/live `/object_info` size and choice-list analysis.
- Complete catalog snapshot comparison.
- Directory enumeration, `file_type`, and metadata timing.
- Safe synthetic flat-directory creation and marker-guarded cleanup.
- Workflow node-type coverage against a saved catalog.
- JSON envelope and self-contained HTML reports.
- Windows, Ubuntu, and macOS GitHub Actions jobs passed for the v0.5.0 commit.

Important limitations:
- `check-workflow` checks **node-type presence only**. It does not validate graph links, required inputs, widget-slot alignment, combo values, deprecations, model files, or nested subgraphs.
- Directory benchmarks are flat and do not yet prove SMB or NFS performance.
- v0.5.0's original measurements were warm-cache Windows local-volume observations. v0.6.0 adds separately recorded Windows NTFS and NAS Btrfs runs with the same warm-up/round methodology; neither is an SMB/NFS measurement.
- CI passing is not evidence that network filesystems were benchmarked.

## v0.6.0 development status

Implemented in the current development branch:

- Configurable unmeasured warm-up cycles (`--warmup-rounds`, default 3) and measured rounds (`--rounds`, default 40, maximum 200).
- Rotating the first measurement operation each round to reduce fixed-order bias.
- Retaining raw timing samples; p95 is withheld below 40 samples and p99 below 200.
- Linux filesystem-type detection from `/proc/self/mountinfo` and Windows volume detection through Win32 APIs, with mount points, server names, volume labels, and mount sources omitted.
- Cross-checking entry, file, and directory counts across all three operations to detect a directory changing during measurement.
- HTML display of filesystem class, warm-up count, and percentile availability.
- Initial local NAS Btrfs synthetic evidence at 5,408 and 50,000 entries, plus Windows NTFS synthetic evidence at the same sizes and a real 463-entry ComfyUI input scan. Raw reports are in `docs/benchmarks/`.

Still outstanding for credible storage coverage:

- Real SMB and NFS measurements on mounted shares.
- Comparable-report diffing with environment/method compatibility checks.
- Opt-in cold-cache testing (without automatic cache flushing).
- Separate nested-directory workload tests.

## Prioritized roadmap

### P0 — v0.5.x: completeness and trust

- Keep English and Chinese READMEs in feature parity; make every command discoverable from both.
- Maintain a clear command reference, examples, report privacy notes, troubleshooting, and explicit limitations.
- Add a versioned JSON report schema and document stable fields, exit codes, and failure behavior.
- Refresh test records whenever CI or real-machine tests change; label CI, unit tests, and hardware/filesystem measurements separately.
- Add CLI smoke tests and fixtures for empty, malformed, oversized, and adversarial input.
- Upload 14-day Windows/Linux/macOS CI build artifacts for smoke testing; permanent release binaries and SHA-256 checksums remain pending.

### P1 — v0.6.x: storage benchmark credibility

- [partial] Test on actual local storage and mounted NAS shares. Local NAS Btrfs and Windows NTFS baselines are recorded; SMB/NFS mounts still need direct tests. Redact server names, mount points, and absolute paths.
- [x] Add explicit warm-up rounds and configurable repetitions. Withhold p95/p99 below the documented sample thresholds.
- [partial] Record OS, architecture, filesystem type, entry/file/directory counts, method, cache mode, and tool version. Linux and Windows filesystem types are detected; macOS identification and richer OS-version metadata remain.
- [ ] Compare two benchmark reports only when their methods and environment metadata are compatible; show differences without declaring a universal winner.
- [ ] Keep cold-cache testing opt-in and documented. Never flush system caches or change mount options automatically.
- [ ] Test flat and nested layouts separately; the default flat test remains aligned with ComfyUI input-dropdown enumeration.

### P2 — v0.7.x: read-only environment snapshot and diff

- Capture ComfyUI revision/version, Python and relevant runtime versions when discoverable, custom-node repository URLs and Git revisions, and Manager snapshot data when present.
- Compare two captures to show added, removed, changed, disabled, or untracked custom nodes.
- Mark file-based or unmanaged nodes as incomplete rather than inventing a revision.
- Never restore, install, update, or disable anything. Do not collect credentials, private tokens, or full environment dumps.

### P3 — v0.8.x: workflow and model preflight

- Rename or clearly label the existing check as node-type coverage so users do not mistake it for full validation.
- Prefer optional integration with `comfy-cli` for full schema-aware workflow validation where it is installed; retain offline Catalog Doctor checks for environments without it.
- If implementing native validation, start with API-format workflows and saved `object_info`; add required-input, type, enum, link, and deprecated-node findings with severity and node/input locations.
- Treat UI-format widget mapping, dynamic combos, widget-slot order, and nested subgraphs as advanced work requiring upstream-compatible fixtures.
- Add read-only model-file presence checks and model-folder hints. Never download model files automatically.

### P4 — v1.0.0: dependable distribution

- Cross-platform release binaries and checksums, clear install/uninstall instructions, shell completion, and reproducible build notes.
- Stable JSON schema and documented exit codes.
- Security review of path handling, symlinks, report redaction, HTTP probing, and synthetic cleanup.
- Real Windows/Linux/macOS CI plus documented NAS/SMB/NFS measurements, without extrapolating one environment's numbers to another.

## Acceptance rules

1. A version is released only for a real user-visible fix, capability, or meaningful documentation/test improvement.
2. Every benchmark claim links to the exact environment, method, sample count, and raw report or reproducible command.
3. CI success, unit-test success, and real hardware/storage measurements are reported as separate evidence.
4. Read-only diagnostics stay read-only. No silent installation, download, deletion, cache flushing, or mount reconfiguration.
5. When upstream already solves a problem well, integrate or clearly delegate rather than creating a weaker duplicate.
