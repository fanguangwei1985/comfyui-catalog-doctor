# NAS Btrfs benchmark samples

Last updated: 2026-12-15

These raw JSON reports were produced by the v0.6.0 development build on the NAS Linux x86_64 host. The tested volume was detected as local `btrfs` through `/proc/self/mountinfo`. Reports intentionally omit the absolute path, mount point, and mount source.

## Method

- Flat synthetic directories containing zero-byte `.png` placeholder files.
- 5,408 and 50,000 files; the tool's ownership marker is excluded from counts.
- 3 unmeasured warm-up cycles per benchmark.
- 40 measured rounds per operation.
- The first operation rotates each measured round.
- Operating-system caches were not flushed or otherwise controlled.
- p95 uses nearest-rank and is displayed from 40 samples; p99 is withheld until 200 samples.

Reproduce with:

```sh
comfyui-catalog-doctor synth --path ./bench-fixtures/flat-5408 --files 5408 --dirs 0
comfyui-catalog-doctor bench-dir --path ./bench-fixtures/flat-5408 --rounds 40 --warmup-rounds 3 --output nas-btrfs-5408.json
comfyui-catalog-doctor clean-synth --path ./bench-fixtures/flat-5408 --confirm
```

Repeat with `flat-50000` and `--files 50000`.

## Results

All times are microseconds (µs). Values below are median / p95.

| Entries | read_dir only | read_dir + file_type | read_dir + metadata | Measured time |
|---:|---:|---:|---:|---:|
| 5,408 | 811 / 1,005 | 820 / 1,015 | 6,661 / 10,840 | 353 ms |
| 50,000 | 7,955 / 8,442 | 8,190 / 8,538 | 66,772 / 72,563 | 3,345 ms |

Raw reports:

- [nas-btrfs-5408.json](nas-btrfs-5408.json)
- [nas-btrfs-50000.json](nas-btrfs-50000.json)

## Interpretation and limits

- These are one set of warm-cache-biased synthetic measurements on one local Btrfs volume, not a universal filesystem ranking.
- The 50,000-entry run scales close to linearly against the 5,408-entry run on this volume.
- In these runs, per-entry metadata calls were materially more expensive than enumeration or `file_type`. This is an observation about this workload and mount, not a claim that `file_type` is always faster on every filesystem.
- The NAS ComfyUI input directory inspected separately contained only one file and one subdirectory, so it was too small to represent a real input-dropdown workload.
- No SMB or NFS mount was present in this NAS test environment. These results are **not** SMB/NFS measurements.
- p99 is null because 40 samples do not meet the configured 200-sample display threshold.
