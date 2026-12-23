use std::ffi::OsString;
use std::os::windows::ffi::{OsStrExt, OsStringExt};

use windows::core::PCWSTR;
use windows::Win32::Foundation::{CloseHandle, HANDLE, INVALID_HANDLE_VALUE};
use windows::Win32::Storage::FileSystem::{
    CreateFileW, GetFinalPathNameByHandleW, FILE_FLAG_BACKUP_SEMANTICS, FILE_NAME_NORMALIZED,
    FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
};

/// Canonical identity of a File Explorer window's displayed folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FolderIdentity {
    /// Standard filesystem folder (local drive, mapped drive, UNC share, OneDrive local folder).
    FileSystem {
        /// Lowercased, canonicalized path used strictly for equality matching.
        canonical: String,
        /// Human-readable display path.
        display: String,
    },
    /// Shell virtual folder (e.g., Recycle Bin, Home, This PC) identified by its parsing name.
    Virtual {
        /// Lowercased desktop-absolute parsing name (e.g., `::{645ff040-...}`).
        parsing_name: String,
        /// Human-readable display name.
        display: String,
    },
    /// Folder identity could not be resolved unambiguously; never treated as a duplicate.
    Unknown,
}

impl FolderIdentity {
    /// Returns a normalized comparison key, or `None` if `Unknown`.
    pub fn comparison_key(&self) -> Option<String> {
        match self {
            FolderIdentity::FileSystem { canonical, .. } => Some(format!("fs:{canonical}")),
            FolderIdentity::Virtual { parsing_name, .. } => Some(format!("virtual:{parsing_name}")),
            FolderIdentity::Unknown => None,
        }
    }

    /// Returns a human-readable label for logging and CLI output.
    pub fn display_label(&self) -> &str {
        match self {
            FolderIdentity::FileSystem { display, .. } => display,
            FolderIdentity::Virtual { display, .. } => display,
            FolderIdentity::Unknown => "<Unknown>",
        }
    }
}

/// Pure string normalization for Windows filesystem paths.
///
/// - Converts `/` to `\`.
/// - Strips `\\?\UNC\` (converting to `\\`) and `\\?\` extended-length prefixes.
/// - Collapses repeated backslashes while preserving leading `\\` for UNC paths.
/// - Normalizes bare drive letters (`C:`) to `c:\`.
/// - Removes trailing `\` except on drive roots (`c:\`).
/// - Lowercases for Windows case-insensitive comparison.
pub fn normalize_fs_path_string(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }

    let mut path = trimmed.replace('/', "\\");

    // Strip Win32 extended-length path prefixes
    if let Some(rest) = strip_prefix_ignore_ascii_case(&path, "\\\\?\\UNC\\") {
        path = format!("\\\\{rest}");
    } else if let Some(rest) = strip_prefix_ignore_ascii_case(&path, "\\\\?\\") {
        path = rest.to_string();
    }

    let is_unc = path.starts_with("\\\\");
    let body = if is_unc {
        path.trim_start_matches('\\')
    } else {
        path.as_str()
    };

    // Collapse repeated backslashes in the body
    let mut collapsed = String::with_capacity(path.len());
    if is_unc {
        collapsed.push_str("\\\\");
    }
    let mut prev_sep = false;
    for ch in body.chars() {
        if ch == '\\' {
            if !prev_sep {
                collapsed.push('\\');
                prev_sep = true;
            }
        } else {
            collapsed.push(ch);
            prev_sep = false;
        }
    }

    // Handle bare drive letter like "C:" -> "C:\"
    if collapsed.len() == 2 && collapsed.as_bytes()[1] == b':' {
        collapsed.push('\\');
    }

    // Trim trailing backslashes unless it's a drive root like "C:\"
    while collapsed.ends_with('\\') {
        let is_drive_root = collapsed.len() == 3 && collapsed.as_bytes()[1] == b':';
        if is_drive_root || collapsed == "\\\\" {
            break;
        }
        collapsed.pop();
    }

    if collapsed.is_empty() || collapsed == "\\\\" {
        return None;
    }

    Some(collapsed.to_lowercase())
}

/// Normalizes a Shell virtual folder parsing name (e.g., `::{645FF040-...}`).
pub fn normalize_virtual_parsing_name(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    Some(trimmed.to_lowercase())
}

/// Resolves symlinks, junctions, and mapped drives using `GetFinalPathNameByHandleW`
/// with metadata-only access (`dwDesiredAccess = 0`, `FILE_FLAG_BACKUP_SEMANTICS`)
/// so OneDrive Files On-Demand placeholders are not hydrated.
///
/// Falls back cleanly to string normalization if the handle cannot be opened
/// (for example, offline OneDrive paths or inaccessible network shares).
pub fn resolve_filesystem_identity(raw_path: &str) -> FolderIdentity {
    let display = raw_path.trim().to_string();
    if display.is_empty() {
        return FolderIdentity::Unknown;
    }

    let resolved = query_final_path_name(&display);
    let source = resolved.as_deref().unwrap_or(&display);

    match normalize_fs_path_string(source) {
        Some(canonical) => FolderIdentity::FileSystem { canonical, display },
        None => FolderIdentity::Unknown,
    }
}

struct HandleGuard(HANDLE);

impl Drop for HandleGuard {
    fn drop(&mut self) {
        if !self.0.is_invalid() && self.0 != INVALID_HANDLE_VALUE {
            unsafe {
                let _ = CloseHandle(self.0);
            }
        }
    }
}

fn query_final_path_name(path: &str) -> Option<String> {
    let wide: Vec<u16> = std::ffi::OsStr::new(path)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();

    let handle = unsafe {
        CreateFileW(
            PCWSTR(wide.as_ptr()),
            0, // Metadata-only access: avoids hydrating OneDrive placeholders
            FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
            None,
            OPEN_EXISTING,
            FILE_FLAG_BACKUP_SEMANTICS,
            None,
        )
    }
    .ok()?;

    let _guard = HandleGuard(handle);

    let mut buf = vec![0u16; 512];
    let len = unsafe { GetFinalPathNameByHandleW(handle, &mut buf, FILE_NAME_NORMALIZED) };
    if len == 0 {
        return None;
    }

    let len = len as usize;
    if len >= buf.len() {
        buf.resize(len + 1, 0);
        let len2 = unsafe { GetFinalPathNameByHandleW(handle, &mut buf, FILE_NAME_NORMALIZED) };
        if len2 == 0 || (len2 as usize) >= buf.len() {
            return None;
        }
        buf.truncate(len2 as usize);
    } else {
        buf.truncate(len);
    }

    OsString::from_wide(&buf).into_string().ok()
}

fn strip_prefix_ignore_ascii_case<'a>(s: &'a str, prefix: &str) -> Option<&'a str> {
    if s.len() >= prefix.len() && s[..prefix.len()].eq_ignore_ascii_case(prefix) {
        Some(&s[prefix.len()..])
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_case_and_slashes() {
        assert_eq!(
            normalize_fs_path_string("D:/GitHub//explorer-dedupe/"),
            Some("d:\\github\\explorer-dedupe".to_string())
        );
        assert_eq!(
            normalize_fs_path_string("d:\\GITHUB\\explorer-dedupe"),
            Some("d:\\github\\explorer-dedupe".to_string())
        );
    }

    #[test]
    fn preserves_drive_root_trailing_backslash() {
        assert_eq!(normalize_fs_path_string("C:\\"), Some("c:\\".to_string()));
        assert_eq!(normalize_fs_path_string("C:"), Some("c:\\".to_string()));
        assert_eq!(normalize_fs_path_string("c:/"), Some("c:\\".to_string()));
    }

    #[test]
    fn strips_extended_length_and_unc_prefixes() {
        assert_eq!(
            normalize_fs_path_string("\\\\?\\C:\\Users\\Test\\Docs\\"),
            Some("c:\\users\\test\\docs".to_string())
        );
        assert_eq!(
            normalize_fs_path_string("\\\\?\\UNC\\Server\\Share\\Folder\\"),
            Some("\\\\server\\share\\folder".to_string())
        );
        assert_eq!(
            normalize_fs_path_string("\\\\Server\\Share\\\\Folder/"),
            Some("\\\\server\\share\\folder".to_string())
        );
    }

    #[test]
    fn normalizes_virtual_parsing_names() {
        assert_eq!(
            normalize_virtual_parsing_name("  ::{645FF040-5081-101B-9F08-00AA002F954E}  "),
            Some("::{645ff040-5081-101b-9f08-00aa002f954e}".to_string())
        );
        assert_eq!(normalize_virtual_parsing_name("   "), None);
    }

    #[test]
    fn unknown_identity_has_no_comparison_key() {
        assert_eq!(FolderIdentity::Unknown.comparison_key(), None);
        assert_eq!(normalize_fs_path_string("   "), None);
    }
}
