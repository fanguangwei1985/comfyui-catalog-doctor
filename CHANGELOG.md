# Changelog

All notable changes to this project are documented here.

## [Unreleased]

- Improve directory benchmark methodology with configurable unmeasured warm-up cycles and rotating operation order.
- Increase the measured-round limit to 200, retain raw samples, and withhold p95/p99 until 40/200 samples respectively.
- Detect Linux and Windows filesystem types, classify remote Windows drives, and redact mount points, server names, volume labels, and mount sources.
- Verify entry, file, and directory counts across all benchmark methods to detect concurrent directory changes.
- Add filesystem and sample-adequacy details to HTML reports.
- Upload short-lived Windows, Linux, and macOS CI build artifacts for smoke testing.

## [0.5.0] - 2026-12-14

- Audit node-type coverage for exported UI workflows and API prompts, including wrapped API requests.
- Group unlisted types by instance count and generate an HTML coverage table.
- Preserve workflow privacy by excluding prompts, widget values, paths and IDs from reports.
- Add example prompt and tests for both formats, invalid records and privacy.

## [0.4.0] - 2026-12-14

- Compare complete catalog snapshots for additions, removals, modifications and size/choice changes.
- Add bounded offline reads and a catalog-change HTML table.
- Test equal-size edits, complete counts, value privacy and malformed input.

## [0.3.1] - 2026-12-08

- Corrected the synthetic benchmark default to create a flat input directory, matching ComfyUI's input dropdown enumeration.
- Excluded the tool's own synthetic ownership marker from benchmark counts.
- Added a guarded synthetic cleanup test and validated 5,408, 50,000, and 200,000 flat files on Windows.
- Split live probe timing into request/body-read time and local analysis time.

## [0.3.0] - 2026-12-08

- Added self-contained HTML reports.
- Added safe synthetic directory generation and marker-guarded cleanup.
- Added local HTTP probe, HTML escaping, and synthetic-directory unit tests.

## [0.2.0] - 2026-12-08

- Added UTF-16LE and UTF-16BE BOM support after testing a real ComfyUI catalog snapshot.
- Added metadata options parsing for dynamic COMBO inputs.
- Added endpoint host/path redaction.
- Added HTTP probing and a 256 MiB response safety limit.

## [0.1.0] - 2026-12-08

- Initial Rust CLI.
- Added offline /object_info analysis.
- Added flat directory enumeration, file-type, and metadata benchmarks.
- Added JSON reports and basic unit tests.
