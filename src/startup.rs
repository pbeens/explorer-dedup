use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::path::Path;

use windows::core::PCWSTR;
use windows::Win32::Foundation::ERROR_FILE_NOT_FOUND;
use windows::Win32::System::Registry::{
    RegCloseKey, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW, HKEY,
    HKEY_CURRENT_USER, KEY_QUERY_VALUE, KEY_SET_VALUE, REG_SZ,
};

const RUN_SUBKEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
const VALUE_NAME: &str = "explorer-dedupe";

struct RegKeyGuard(HKEY);

impl Drop for RegKeyGuard {
    fn drop(&mut self) {
        if !self.0.is_invalid() {
            unsafe {
                let _ = RegCloseKey(self.0);
            }
        }
    }
}

fn to_wide_null(s: &str) -> Vec<u16> {
    OsStr::new(s)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}

/// Formats an executable path as a quoted Windows `Run` registry command string
/// that launches minimized to the taskbar on sign-in.
pub fn format_run_command(exe_path: &Path) -> String {
    format!("\"{}\" --minimized", exe_path.display())
}

/// Returns true if `explorer-dedupe` is registered under `HKCU\...\Run`.
pub fn is_startup_enabled() -> bool {
    let subkey = to_wide_null(RUN_SUBKEY);
    let value_name = to_wide_null(VALUE_NAME);
    let mut hkey = HKEY::default();

    let status = unsafe {
        RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(subkey.as_ptr()),
            0,
            KEY_QUERY_VALUE,
            &mut hkey,
        )
    };
    if status.is_err() {
        return false;
    }
    let _guard = RegKeyGuard(hkey);

    let mut data_len = 0u32;
    let query = unsafe {
        RegQueryValueExW(
            hkey,
            PCWSTR(value_name.as_ptr()),
            None,
            None,
            None,
            Some(&mut data_len),
        )
    };
    query.is_ok() && data_len > 0
}

/// Enables or disables starting `explorer-dedupe` automatically when the current user signs in.
pub fn set_startup_enabled(enable: bool) -> windows::core::Result<()> {
    let subkey = to_wide_null(RUN_SUBKEY);
    let value_name = to_wide_null(VALUE_NAME);
    let mut hkey = HKEY::default();

    unsafe {
        RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(subkey.as_ptr()),
            0,
            KEY_SET_VALUE,
            &mut hkey,
        )
        .ok()?;
    }
    let _guard = RegKeyGuard(hkey);

    if enable {
        let exe = std::env::current_exe().map_err(|_| windows::core::Error::from_win32())?;
        let command = format_run_command(&exe);
        let wide = to_wide_null(&command);
        let bytes: &[u8] = unsafe {
            std::slice::from_raw_parts(wide.as_ptr() as *const u8, wide.len() * std::mem::size_of::<u16>())
        };
        unsafe {
            RegSetValueExW(
                hkey,
                PCWSTR(value_name.as_ptr()),
                0,
                REG_SZ,
                Some(bytes),
            )
            .ok()?;
        }
    } else {
        let status = unsafe { RegDeleteValueW(hkey, PCWSTR(value_name.as_ptr())) };
        if status.is_err() && status != ERROR_FILE_NOT_FOUND {
            return Err(windows::core::Error::from(status));
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quotes_exe_path_for_registry_run_value() {
        let cmd = format_run_command(Path::new(r"C:\Program Files\explorer-dedupe\explorer-dedupe.exe"));
        assert_eq!(
            cmd,
            r#""C:\Program Files\explorer-dedupe\explorer-dedupe.exe" --minimized"#
        );
    }
}
