# Test results

Last updated: 2026-12-08

## Build environment

- Host: Windows x64 workstation
- Rust: 1.96.0
- Cargo: 1.96.0
- Build target: x86_64-pc-windows-msvc
- Storage tests: local Windows volume, warm-cache repeated runs

## Automated checks

| Check | Result |
|---|---:|
| `cargo fmt --all` | Passed |
| `cargo test --all-targets` | 12 passed, 0 failed |
| `cargo clippy --all-targets -- -D warnings` | Passed |
| `cargo build --release` | Passed |

The test suite includes UTF-16LE/BE decoding, dynamic COMBO options, local HTTP probe behavior, endpoint redaction, HTML escaping, read-only directory scans, synthetic-directory ownership markers, and guarded cleanup.

## Real ComfyUI snapshot

A locally saved ComfyUI object_info snapshot was used to validate UTF-16LE handling:

- File size: 30,371,966 bytes (about 29.0 MiB)
- Encoding: UTF-16LE with BOM
- Node definitions: 5,292
- Recognized input choices: 175,982

This was an existing saved snapshot, not a live endpoint response. Its recorded file timestamp was 2026-10-02, so it should not be treated as a current catalog snapshot.

The live probe command was also tested against a local mock HTTP server by unit test. A live ComfyUI endpoint was not available at the time of the workstation probe.

## Existing local ComfyUI input directory

One local input directory contained:

- 457 entries
- 437 files
- 20 subdirectories

Five warm-cache rounds completed successfully. The absolute path is intentionally not recorded in this document or in the generated report.

## Flat synthetic directory benchmarks

Synthetic directories were created on a local Windows volume, benchmarked, and then removed using the marker-guarded cleanup command. Files were zero-byte .png placeholders, not valid images.

| Files | Rounds | read_dir p50 / p95 | file_type p50 / p95 | metadata p50 / p95 |
|---:|---:|---:|---:|---:|
| 5,408 | 5 | 2,121 / 2,211 µs | 2,111 / 2,143 µs | 2,135 / 2,169 µs |
| 50,000 | 3 | 21,112 / 21,250 µs | 21,184 / 21,591 µs | 21,327 / 21,704 µs |
| 200,000 | 3 | 83,241 / 87,133 µs | 86,549 / 89,107 µs | 85,842 / 88,379 µs |

With only 3–5 rounds, p95 and p99 resolve to the highest observed sample, so these are smoke-test baselines rather than statistically strong tail-latency estimates. Use the maximum 20 rounds for more useful p95/p99 comparisons.

### Interpretation

On this particular local Windows volume with warm-cache runs, the three methods were close. This does **not** demonstrate a meaningful Rust speedup for metadata calls. The result is useful mainly as a baseline and as proof that the benchmark can handle up to 200,000 flat entries.

## Not yet tested

- SMB share
- NFS mount
- NAS volume
- Cold-cache runs
- Concurrent ComfyUI generation while probing or scanning
- Linux and macOS native builds (CI is configured, but those runners have not yet reported results)

Do not use the local SSD numbers as evidence about NAS or network-filesystem performance.
