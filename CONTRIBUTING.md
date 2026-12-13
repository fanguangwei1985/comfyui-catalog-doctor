# Contributing

Thanks for considering a contribution.

## Before opening an issue

- Confirm the issue is reproducible with the latest project version.
- Include the operating system, filesystem type if known, storage type, file count, and command used.
- Do not attach private model names, absolute paths, authentication tokens, or unredacted endpoint URLs.
- State whether the measurement was warm-cache or cold-cache.

## Development setup

Install the current stable Rust toolchain, then run:

```sh
cargo fmt --all -- --check
cargo test --all-targets
cargo clippy --all-targets -- -D warnings
cargo build --release
```

## Pull requests

- Keep changes focused and explain the user problem being addressed.
- Add unit tests for new parsing, reporting, or safety behavior.
- Do not add telemetry, automatic uploads, or network calls outside the explicit `probe` command.
- Do not add destructive filesystem operations without explicit confirmation and safety checks.
- Include benchmark environment details when changing performance-sensitive code.
- Avoid claiming a speedup from a single warm-cache run.

## Benchmark quality

For performance changes, report the exact command, number of files, directory layout, storage/mount type, repetitions, and p50/p95/p99. Compare like with like and do not mix synthetic local-disk data with NAS/SMB/NFS results.
