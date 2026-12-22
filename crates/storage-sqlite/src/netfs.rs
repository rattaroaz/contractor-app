use std::path::Path;

use ca_storage_core::StorageError;

/// Refuse database paths on network filesystems where detectable.
pub fn refuse_network_path(path: &Path) -> Result<(), StorageError> {
    let text = path.to_string_lossy();
    if text.starts_with("\\\\") || text.starts_with("//") {
        return Err(StorageError::NetworkFilesystem(text.into_owned()));
    }
    #[cfg(target_os = "linux")]
    {
        if let Some(fstype) = linux_fstype(path) {
            refuse_if_network(path, &fstype)?;
        }
    }
    #[cfg(target_os = "macos")]
    {
        if let Some(fstype) = macos_fstype(path) {
            refuse_if_network(path, &fstype)?;
        }
    }
    Ok(())
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
fn refuse_if_network(path: &Path, fstype: &str) -> Result<(), StorageError> {
    let lower = fstype.to_ascii_lowercase();
    if matches!(
        lower.as_str(),
        "nfs"
            | "nfs4"
            | "cifs"
            | "smb"
            | "smb2"
            | "smbfs"
            | "afpfs"
            | "webdav"
            | "ftp"
            | "fuse.sshfs"
            | "afs"
            | "ncpfs"
    ) {
        return Err(StorageError::NetworkFilesystem(format!(
            "{} is on {fstype}",
            path.display()
        )));
    }
    Ok(())
}

#[cfg(target_os = "macos")]
fn macos_fstype(path: &Path) -> Option<String> {
    let target = path.parent().unwrap_or(path);
    let output = std::process::Command::new("stat")
        .args(["-f", "%T", &target.to_string_lossy()])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if text.is_empty() { None } else { Some(text) }
}

#[cfg(target_os = "linux")]
fn linux_fstype(path: &Path) -> Option<String> {
    let canon = std::fs::canonicalize(path.parent().unwrap_or(path)).unwrap_or_else(|_| path.to_path_buf());
    let mountinfo = std::fs::read_to_string("/proc/self/mountinfo").ok()?;
    let mut best: Option<(usize, String)> = None;
    for line in mountinfo.lines() {
        // mountinfo: ... mountpoint ... - fstype source ...
        let Some((left, right)) = line.split_once(" - ") else {
            continue;
        };
        let mount_point = left.split_whitespace().nth(4)?;
        let fstype = right.split_whitespace().next()?;
        let mount_point = unescape_mount(mount_point);
        if canon.starts_with(&mount_point) {
            let len = mount_point.len();
            if best.as_ref().map(|(l, _)| len > *l).unwrap_or(true) {
                best = Some((len, fstype.to_string()));
            }
        }
    }
    best.map(|(_, t)| t)
}

#[cfg(target_os = "linux")]
fn unescape_mount(text: &str) -> String {
    text.replace("\\040", " ")
        .replace("\\011", "\t")
        .replace("\\012", "\n")
        .replace("\\134", "\\")
}
