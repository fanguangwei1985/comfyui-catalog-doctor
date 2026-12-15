# Test results

Last updated: 2026-12-15

## v0.5.0 cross-platform CI

The v0.5.0 commit `933ede0456ec301161ce34f1a2895e69ccb04285` passed GitHub Actions run [49152368742](https://github.com/fanguangwei1985/comfyui-catalog-doctor/actions/runs/49152368742).

| GitHub runner | Format check | Tests | Clippy | Release build | Job |
|---|---:|---:|---:|---:|---:|
| `windows-latest` | Passed | 19 passed | Passed | Passed | Success |
| `ubuntu-latest` | Passed | 19 passed | Passed | Passed | Success |
| `macos-latest` | Passed | 19 passed | Passed | Passed | Success |

This verifies the automated source/build checks on GitHub-hosted runners. It does **not** verify real NAS/SMB/NFS performance, ComfyUI end-to-end execution, cold-cache behavior, or concurrent generation workloads.

## v0.6.0 development: NAS Btrfs synthetic benchmark

- Host class: NAS Linux x86_64.
- Rust toolchain: 1.100.1, installed in an isolated project toolchain directory (not system-wide).
- Filesystem detected by the tool: local Btrfs.
- Workload: zero-byte synthetic `.png` placeholders; 3 unmeasured warm-up cycles and 40 measured rounds.
- The ownership marker was excluded from all entry counts.
- The benchmark reports omit the absolute path, mount point, and mount source.

### Local NAS build and test checks

| Check | Result |
|---|---:|
| `cargo fmt --all -- --check` | Passed |
| `cargo test --all-targets` | 26 passed, 0 failed |
| `cargo clippy --all-targets -- -D warnings` | Passed |
| `cargo build --release` | Passed |
| Read-only smoke test against the NAS ComfyUI input directory | Passed; 1 file and 1 subdirectory, too small for a performance claim |

These are local NAS checks. Cross-platform GitHub CI for the v0.6.0 development branch passed in run `49502420870`; Windows, Linux, and macOS jobs all succeeded and uploaded short-lived binaries.

| Entries | read_dir median / p95 | read_dir + file_type median / p95 | read_dir + metadata median / p95 | Warm-up / measured time |
|---:|---:|---:|---:|---:|
| 5,408 | 811 / 1,005 µs | 820 / 1,015 µs | 6,661 / 10,840 µs | 25 / 353 ms |
| 50,000 | 7,955 / 8,442 µs | 8,190 / 8,538 µs | 66,772 / 72,563 µs | 239 / 3,345 ms |

Raw reports and exact reproduction notes are in [docs/benchmarks/](benchmarks/README.md). These are single-run, local Btrfs, warm-cache-biased synthetic measurements; they are not a universal filesystem comparison. p99 is null because 40 samples are below the 200-sample display threshold.

The NAS ComfyUI input directory inspected separately contained only one file and one subdirectory, so it was too small to represent a realistic dropdown workload. No SMB or NFS mount was present in this NAS test environment; **SMB and NFS remain untested**.

## v0.6.0 development: Windows NTFS benchmark

- Windows x64 artifact built by GitHub Actions; CI run `49502420870` passed on Windows, Linux, and macOS. Each platform uploaded a 14-day build artifact.
- Windows volume detection reported `NTFS`, class `local`, using Win32 volume APIs.
- Actual ComfyUI input directory: 463 immediate entries (439 files, 24 directories), read-only scan.
- Synthetic NTFS workloads: 5,408 and 50,000 zero-byte `.png` placeholders.
- Both real and synthetic runs used 3 warm-up cycles and 40 measured rounds.

| Workload | Entries | read_dir median / p95 | file_type median / p95 | metadata median / p95 | Warm-up / measured time |
|---|---:|---:|---:|---:|---:|
| Real ComfyUI input | 463 | 162 / 183 µs | 161 / 181 µs | 161 / 171 µs | 4 / 19 ms |
| Synthetic | 5,408 | 1,988 / 2,247 µs | 1,950 / 2,479 µs | 1,980 / 2,348 µs | 17 / 242 ms |
| Synthetic | 50,000 | 19,513 / 22,982 µs | 18,644 / 22,784 µs | 18,930 / 23,097 µs | 193 / 2,337 ms |

Raw reports are included in `docs/benchmarks/`. These Windows measurements are a per-host NTFS baseline, not a controlled comparison against the NAS Btrfs host. The three operations were close in this Windows run; Btrfs metadata calls were substantially slower relative to enumeration in the separate NAS run. That is an observation about these two environments, not a universal filesystem rule.

SMB and NFS client mounts are still untested.

## Initial Windows v0.3.1 build and benchmark

### Build environment

- Host: Windows x64 workstation
- Rust: 1.96.0
- Cargo: 1.96.0
- Build target: x86_64-pc-windows-msvc
- Storage tests: local Windows volume, warm-cache repeated runs

### Automated checks at v0.3.1

| Check | Result |
|---|---:|
| `cargo fmt --all` | Passed |
| `cargo test --all-targets` | 12 passed, 0 failed |
| `cargo clippy --all-targets -- -D warnings` | Passed |
| `cargo build --release` | Passed |

The v0.3.1 test suite included UTF-16LE/BE decoding, dynamic COMBO options, local HTTP probe behavior, endpoint redaction, HTML escaping, read-only directory scans, synthetic-directory ownership markers, and guarded cleanup.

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

With only 3–5 rounds, p95 and p99 resolve to the highest observed sample, so these are smoke-test baselines rather than statistically strong tail-latency estimates. The current benchmark allows up to 20 rounds; the next benchmark-methodology improvement should add explicit warm-up and a larger configurable sample count before making tail-latency claims.

### Interpretation

On this particular local Windows volume with warm-cache runs, the three methods were close. This does **not** demonstrate a meaningful Rust speedup for metadata calls. The result is useful mainly as a baseline and as proof that the benchmark can handle up to 200,000 flat entries.

## Not yet tested

- SMB share
- NFS mount
- NAS volume
- Cold-cache runs
- Concurrent ComfyUI generation while probing or scanning
- Real filesystem performance comparisons on Linux and macOS (CI builds/tests are not storage benchmarks)

Do not use the local SSD numbers as evidence about NAS or network-filesystem performance.
