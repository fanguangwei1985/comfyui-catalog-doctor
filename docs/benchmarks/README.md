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

## Windows NTFS samples

These reports were produced by the Windows x64 CI artifact on a Windows workstation. The test volume was identified as local NTFS through Win32 volume APIs. The actual ComfyUI input directory was scanned read-only; no filenames or absolute paths are included in the reports.

Method: 3 unmeasured warm-up cycles, 40 measured rounds, rotating operation order, OS-managed caches (not flushed). Synthetic directories again contained zero-byte `.png` placeholders.

| Workload | Entries | read_dir median / p95 | read_dir + file_type median / p95 | read_dir + metadata median / p95 | Warm-up / measured time |
|---|---:|---:|---:|---:|---:|
| Real ComfyUI input | 463 (439 files, 24 dirs) | 162 / 183 µs | 161 / 181 µs | 161 / 171 µs | 4 / 19 ms |
| Synthetic | 5,408 | 1,988 / 2,247 µs | 1,950 / 2,479 µs | 1,980 / 2,348 µs | 17 / 242 ms |
| Synthetic | 50,000 | 19,513 / 22,982 µs | 18,644 / 22,784 µs | 18,930 / 23,097 µs | 193 / 2,337 ms |

Raw reports:

- [windows-ntfs-comfyui-input.json](windows-ntfs-comfyui-input.json)
- [windows-ntfs-5408.json](windows-ntfs-5408.json)
- [windows-ntfs-50000.json](windows-ntfs-50000.json)

## Interpretation and limits

- These are per-host baselines, not a controlled ranking of NTFS against Btrfs: the Windows workstation and NAS differ in hardware, storage device, kernel, and runtime.
- Within these Windows NTFS runs, enumeration, `file_type`, and metadata medians were close. Within the NAS Btrfs runs, metadata calls were substantially more expensive. This is an observed difference between these specific environments, not a universal rule.
- The real Windows ComfyUI input directory had 463 immediate entries and is more representative than the NAS input directory inspected during this run, which had only two entries.
- Both synthetic workloads use empty placeholder files, not valid images. They measure directory operations, not image decoding or ComfyUI workflow execution.
- All reports are single-run, warm-cache-biased measurements. p95 is descriptive and p99 is withheld below 200 samples; neither is a confidence interval.
- No SMB or NFS client mount was included in these reports. SMB/NFS remain untested.
