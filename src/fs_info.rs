//! Best-effort filesystem identification without exposing mount paths or sources.
use serde_json::{Value, json};
use std::path::Path;

#[cfg(target_os = "linux")]
use std::path::PathBuf;

#[cfg(target_os = "linux")]
#[derive(Debug, Clone, PartialEq, Eq)]
struct MountInfo {
    mount_point: PathBuf,
    filesystem_type: String,
}

#[cfg(target_os = "linux")]
fn unescape_mount_field(value: &str) -> String {
    let bytes = value.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut index = 0;

    while index < bytes.len() {
        if bytes[index] == b'\\'
            && index + 3 < bytes.len()
            && (b'0'..=b'7').contains(&bytes[index + 1])
            && (b'0'..=b'7').contains(&bytes[index + 2])
            && (b'0'..=b'7').contains(&bytes[index + 3])
        {
            let byte = (bytes[index + 1] - b'0') * 64
                + (bytes[index + 2] - b'0') * 8
                + (bytes[index + 3] - b'0');
            decoded.push(byte);
            index += 4;
        } else {
            decoded.push(bytes[index]);
            index += 1;
        }
    }

    String::from_utf8_lossy(&decoded).into_owned()
}

#[cfg(target_os = "linux")]
fn parse_mountinfo(contents: &str) -> Vec<MountInfo> {
    contents
        .lines()
        .filter_map(|line| {
            let (mount_fields, filesystem_fields) = line.split_once(" - ")?;
            let mount_fields: Vec<&str> = mount_fields.split_whitespace().collect();
            let filesystem_fields: Vec<&str> = filesystem_fields.split_whitespace().collect();

            if mount_fields.len() < 5 || filesystem_fields.is_empty() {
                return None;
            }

            Some(MountInfo {
                mount_point: PathBuf::from(unescape_mount_field(mount_fields[4])),
                filesystem_type: filesystem_fields[0].to_owned(),
            })
        })
        .collect()
}

#[cfg(target_os = "linux")]
fn select_mount_info<'a>(path: &Path, mounts: &'a [MountInfo]) -> Option<&'a MountInfo> {
    mounts
        .iter()
        .filter(|mount| path.starts_with(&mount.mount_point))
        .max_by_key(|mount| mount.mount_point.components().count())
}

#[cfg(target_os = "linux")]
fn classify_filesystem(filesystem_type: &str) -> &'static str {
    match filesystem_type.to_ascii_lowercase().as_str() {
        "cifs" | "smb3" | "nfs" | "nfs4" | "sshfs" | "9p" | "ceph" | "glusterfs" | "davfs"
        | "fuse.rclone" | "fuse.s3fs" | "fuse.sshfs" => "network_or_remote",
        "btrfs" | "ext2" | "ext3" | "ext4" | "xfs" | "zfs" | "ntfs" | "ntfs3" | "apfs"
        | "exfat" | "vfat" | "fat" | "f2fs" | "bcachefs" | "refs" => "local",
        "tmpfs" | "ramfs" | "overlay" => "virtual",
        _ if filesystem_type.to_ascii_lowercase().starts_with("fuse.") => "fuse_or_unknown",
        _ => "unknown",
    }
}

/// Return filesystem type and a coarse class when the operating system exposes it.
/// Mount source, server name, mount point, and absolute target path are never returned.
pub(crate) fn filesystem_info(path: &Path) -> Value {
    #[cfg(target_os = "linux")]
    {
        let canonical_path = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
        let detected = std::fs::read_to_string("/proc/self/mountinfo")
            .ok()
            .and_then(|contents| {
                let mounts = parse_mountinfo(&contents);
                select_mount_info(&canonical_path, &mounts).cloned()
            });

        if let Some(mount) = detected {
            return json!({
                "type": mount.filesystem_type,
                "class": classify_filesystem(&mount.filesystem_type),
                "detected_by": "linux_mountinfo",
                "mount_source_redacted": true
            });
        }

        json!({
            "type": null,
            "class": "unknown",
            "detected_by": "unavailable",
            "mount_source_redacted": true
        })
    }

    #[cfg(not(target_os = "linux"))]
    {
        let _ = path;
        json!({
            "type": null,
            "class": "unknown",
            "detected_by": "unsupported_on_this_platform",
            "mount_source_redacted": true
        })
    }
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;

    #[test]
    fn selects_the_most_specific_mount_and_decodes_escaped_spaces() {
        let contents = concat!(
            "36 25 0:32 / / rw,relatime - overlay overlay rw\n",
            "37 36 259:4 / /data_n009 rw,relatime - btrfs /dev/nvme1n1p4 rw\n",
            "38 37 0:52 / /data_n009/network\\040share rw,relatime - cifs //10.0.0.1/share rw\n"
        );
        let mounts = parse_mountinfo(contents);
        let selected = select_mount_info(Path::new("/data_n009/network share/project"), &mounts)
            .expect("the nested CIFS mount should match");

        assert_eq!(selected.filesystem_type, "cifs");
        assert_eq!(
            selected.mount_point,
            PathBuf::from("/data_n009/network share")
        );
    }

    #[test]
    fn classifies_local_and_remote_filesystems_without_sources() {
        assert_eq!(classify_filesystem("btrfs"), "local");
        assert_eq!(classify_filesystem("cifs"), "network_or_remote");
        assert_eq!(classify_filesystem("nfs4"), "network_or_remote");
        assert_eq!(classify_filesystem("fuse.rclone"), "network_or_remote");
        assert_eq!(classify_filesystem("mysteryfs"), "unknown");
    }

    #[test]
    fn mount_parser_ignores_malformed_lines() {
        assert!(parse_mountinfo("not a mount record").is_empty());
    }

    #[test]
    fn filesystem_report_never_exposes_mount_point_or_source() {
        let report = filesystem_info(Path::new("/tmp"));
        assert_eq!(report["mount_source_redacted"], true);
        assert!(report.get("mount_point").is_none());
        assert!(report.get("mount_source").is_none());
        assert!(!report.to_string().contains("/dev/"));
        assert!(!report.to_string().contains("/tmp"));
    }
}
