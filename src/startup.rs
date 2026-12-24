use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::path::Path;

use windows::core::PCWSTR;
use windows::Win32::Foundation::ERROR_FILE_NOT_FOUND;
use windows::Win32::System::Registry::{
    RegCloseKey, RegCreateKeyExW, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW,
    RegSetValueExW, HKEY, HKEY_CURRENT_USER, KEY_QUERY_VALUE, KEY_SET_VALUE, REG_DWORD,
    REG_OPTION_NON_VOLATILE, REG_SZ,
};

const RUN_SUBKEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
const VALUE_NAME: &str = "explorer-dedupe";
const PREFS_SUBKEY: &str = "Software\\explorer-dedupe";
const COMPACT_BAR_VALUE: &str = "CompactBar";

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

/// Returns true if the user enabled the always-on-top compact bottom-left bar mode.
pub fn is_compact_bar_enabled() -> bool {
    let subkey = to_wide_null(PREFS_SUBKEY);
    let value_name = to_wide_null(COMPACT_BAR_VALUE);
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

    let mut data: u32 = 0;
    let mut data_len = std::mem::size_of::<u32>() as u32;
    let query = unsafe {
        RegQueryValueExW(
            hkey,
            PCWSTR(value_name.as_ptr()),
            None,
            None,
            Some(&mut data as *mut u32 as *mut u8),
            Some(&mut data_len),
        )
    };
    query.is_ok() && data != 0
}

/// Persists whether always-on-top compact bottom-left bar mode is enabled.
pub fn set_compact_bar_enabled(enable: bool) -> windows::core::Result<()> {
    let subkey = to_wide_null(PREFS_SUBKEY);
    let value_name = to_wide_null(COMPACT_BAR_VALUE);
    let mut hkey = HKEY::default();

    unsafe {
        RegCreateKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(subkey.as_ptr()),
            0,
            None,
            REG_OPTION_NON_VOLATILE,
            KEY_SET_VALUE,
            None,
            &mut hkey,
            None,
        )
        .ok()?;
    }
    let _guard = RegKeyGuard(hkey);

    let val: u32 = if enable { 1 } else { 0 };
    let bytes = val.to_le_bytes();
    unsafe {
        RegSetValueExW(
            hkey,
            PCWSTR(value_name.as_ptr()),
            0,
            REG_DWORD,
            Some(&bytes),
        )
        .ok()?;
    }
    Ok(())
}

/// Persisted window position and dimensions (`x, y, width, height`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SavedWindowBounds {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

fn read_reg_i32(hkey: HKEY, name: &str) -> Option<i32> {
    let value_name = to_wide_null(name);
    let mut data: u32 = 0;
    let mut data_len = std::mem::size_of::<u32>() as u32;
    let status = unsafe {
        RegQueryValueExW(
            hkey,
            PCWSTR(value_name.as_ptr()),
            None,
            None,
            Some(&mut data as *mut u32 as *mut u8),
            Some(&mut data_len),
        )
    };
    if status.is_ok() && data_len == std::mem::size_of::<u32>() as u32 {
        Some(data as i32)
    } else {
        None
    }
}

fn write_reg_i32(hkey: HKEY, name: &str, val: i32) -> windows::core::Result<()> {
    let value_name = to_wide_null(name);
    let bytes = (val as u32).to_le_bytes();
    unsafe {
        RegSetValueExW(
            hkey,
            PCWSTR(value_name.as_ptr()),
            0,
            REG_DWORD,
            Some(&bytes),
        )
        .ok()
    }
}

/// Loads the last saved main window bounds from `HKCU\Software\explorer-dedupe`.
pub fn load_window_bounds() -> Option<SavedWindowBounds> {
    let subkey = to_wide_null(PREFS_SUBKEY);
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
        return None;
    }
    let _guard = RegKeyGuard(hkey);

    let x = read_reg_i32(hkey, "WinX")?;
    let y = read_reg_i32(hkey, "WinY")?;
    let width = read_reg_i32(hkey, "WinW")?;
    let height = read_reg_i32(hkey, "WinH")?;
    if width < 320 || height < 320 {
        return None;
    }
    Some(SavedWindowBounds {
        x,
        y,
        width,
        height,
    })
}

/// Saves the main window bounds to `HKCU\Software\explorer-dedupe`.
pub fn save_window_bounds(bounds: SavedWindowBounds) -> windows::core::Result<()> {
    let subkey = to_wide_null(PREFS_SUBKEY);
    let mut hkey = HKEY::default();
    unsafe {
        RegCreateKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(subkey.as_ptr()),
            0,
            None,
            REG_OPTION_NON_VOLATILE,
            KEY_SET_VALUE,
            None,
            &mut hkey,
            None,
        )
        .ok()?;
    }
    let _guard = RegKeyGuard(hkey);

    write_reg_i32(hkey, "WinX", bounds.x)?;
    write_reg_i32(hkey, "WinY", bounds.y)?;
    write_reg_i32(hkey, "WinW", bounds.width)?;
    write_reg_i32(hkey, "WinH", bounds.height)?;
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
