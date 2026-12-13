# Research notes: ComfyUI catalog and input-directory performance

## Community problem

ComfyUI issue #17371 reports that a populated input directory can make /object_info much slower on Windows. The reporter measured approximately 6.16 seconds with 5,408 input entries versus approximately 0.16 seconds with an empty directory in one environment. The issue also includes a standalone Python comparison where repeated os.path.isfile checks were much slower than os.scandir plus DirEntry.is_file.

Source: https://github.com/Comfy-Org/ComfyUI/issues/17371

## Related upstream work

PR #17372 proposes a shared folder_paths.get_input_files() helper based on os.scandir for several built-in input nodes. The PR's stated Linux synthetic-directory measurement was 31.0 ms before and 3.5 ms after for 5,408 files. It explicitly notes that Windows end-to-end /object_info latency was not measured in that patch report.

Source: https://github.com/Comfy-Org/ComfyUI/pull/17372

The PR status should be checked again before making claims about whether it has merged.

## What this project measures

- Saved or live /object_info response size.
- Per-node serialized JSON size.
- Recognized legacy input-choice arrays and metadata options arrays.
- Flat directory enumeration time.
- Flat directory enumeration plus DirEntry::file_type.
- Flat directory enumeration plus per-entry metadata.

## What this project does not prove

- It does not prove Rust will make ComfyUI itself faster.
- It does not reproduce Python's exact implementation in every filesystem condition.
- It does not measure recursive model-directory scans.
- It does not measure ComfyUI frontend rendering or browser memory.
- It does not measure SMB/NFS/NAS performance until run directly against those mounts.
- It does not measure cold-cache behavior or concurrent ComfyUI generation load.

The goal is to create reproducible, privacy-conscious evidence that can help users and maintainers isolate the bottleneck.
