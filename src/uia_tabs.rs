use std::time::Duration;

use windows::core::{BSTR, VARIANT};
use windows::Win32::Foundation::{BOOL, HWND, LPARAM};
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};
use windows::Win32::UI::Accessibility::{
    CUIAutomation, IUIAutomation, IUIAutomationElement, IUIAutomationInvokePattern,
    IUIAutomationSelectionItemPattern, TreeScope_Descendants, UIA_AutomationIdPropertyId,
    UIA_ControlTypePropertyId, UIA_InvokePatternId, UIA_SelectionItemPatternId,
    UIA_TabItemControlTypeId,
};
use windows::Win32::UI::WindowsAndMessaging::{EnumChildWindows, GetClassNameW};

use crate::explorer::enumerate_explorer_windows;

unsafe extern "system" fn find_first_shell_tab_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let mut buf = [0u16; 64];
    let len = GetClassNameW(hwnd, &mut buf);
    if len > 0 && String::from_utf16_lossy(&buf[..len as usize]) == "ShellTabWindowClass" {
        let out = lparam.0 as *mut isize;
        if !out.is_null() {
            *out = hwnd.0 as isize;
        }
        return BOOL(0); // Stop enumeration at the topmost Z-order ShellTabWindowClass
    }
    BOOL(1)
}

/// Returns the topmost Z-order (currently active) `ShellTabWindowClass` descendant HWND
/// inside a Windows 11 `CabinetWClass` window, or `0` if unavailable.
pub fn active_shell_tab_hwnd(cabinet_hwnd: isize) -> isize {
    let parent = HWND(cabinet_hwnd as *mut _);
    if parent.0.is_null() {
        return 0;
    }
    let mut found: isize = 0;
    let _ = unsafe {
        EnumChildWindows(
            parent,
            Some(find_first_shell_tab_proc),
            LPARAM(&mut found as *mut isize as isize),
        )
    };
    found
}

fn find_tab_items(
    uia: &IUIAutomation,
    cabinet_hwnd: isize,
) -> Option<Vec<(IUIAutomationElement, String)>> {
    let root = unsafe { uia.ElementFromHandle(HWND(cabinet_hwnd as *mut _)).ok()? };
    let cond = unsafe {
        uia.CreatePropertyCondition(
            UIA_ControlTypePropertyId,
            &VARIANT::from(UIA_TabItemControlTypeId.0),
        )
        .ok()?
    };
    let arr = unsafe { root.FindAll(TreeScope_Descendants, &cond).ok()? };
    let len = unsafe { arr.Length().ok()? };

    let mut items = Vec::with_capacity(len.max(0) as usize);
    for i in 0..len {
        if let Ok(elem) = unsafe { arr.GetElement(i) } {
            let name = unsafe { elem.CurrentName() }
                .ok()
                .map(|b| b.to_string())
                .unwrap_or_default();
            items.push((elem, name));
        }
    }
    Some(items)
}

fn select_uia_tab_element(elem: &IUIAutomationElement) -> bool {
    let Ok(pattern): windows::core::Result<IUIAutomationSelectionItemPattern> =
        (unsafe { elem.GetCurrentPatternAs(UIA_SelectionItemPatternId) })
    else {
        return false;
    };
    unsafe { pattern.Select().is_ok() }
}

fn invoke_tab_close_button(uia: &IUIAutomation, tab_elem: &IUIAutomationElement) -> bool {
    let Ok(cond) = (unsafe {
        uia.CreatePropertyCondition(
            UIA_AutomationIdPropertyId,
            &VARIANT::from(BSTR::from("CloseButton")),
        )
    }) else {
        return false;
    };

    let Ok(btn) = (unsafe { tab_elem.FindFirst(TreeScope_Descendants, &cond) }) else {
        return false;
    };

    let Ok(invoke): windows::core::Result<IUIAutomationInvokePattern> =
        (unsafe { btn.GetCurrentPatternAs(UIA_InvokePatternId) })
    else {
        return false;
    };

    unsafe { invoke.Invoke().is_ok() }
}

/// Switches a multi-tab Windows 11 File Explorer window to the tab matching `target_tab_hwnd`.
///
/// Uses `SelectionItemPattern::Select()` and verifies via `active_shell_tab_hwnd` that the
/// exact `target_tab_hwnd` became active.
pub fn select_tab_by_hwnd(
    cabinet_hwnd: isize,
    target_tab_hwnd: isize,
    expected_title: &str,
) -> bool {
    if cabinet_hwnd == 0 || target_tab_hwnd == 0 {
        return false;
    }
    if active_shell_tab_hwnd(cabinet_hwnd) == target_tab_hwnd {
        return true;
    }

    let Ok(uia): windows::core::Result<IUIAutomation> =
        (unsafe { CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER) })
    else {
        return false;
    };

    let Some(items) = find_tab_items(&uia, cabinet_hwnd) else {
        return false;
    };

    // Try tabs whose title matches `expected_title` first, then fall back to remaining tabs.
    let mut ordered_indices: Vec<usize> = items
        .iter()
        .enumerate()
        .filter(|(_, (_, name))| {
            !expected_title.is_empty() && name.eq_ignore_ascii_case(expected_title)
        })
        .map(|(i, _)| i)
        .collect();

    for i in 0..items.len() {
        if !ordered_indices.contains(&i) {
            ordered_indices.push(i);
        }
    }

    for idx in ordered_indices {
        let (ref elem, _) = items[idx];
        if !select_uia_tab_element(elem) {
            continue;
        }
        std::thread::sleep(Duration::from_millis(80));
        if active_shell_tab_hwnd(cabinet_hwnd) == target_tab_hwnd {
            return true;
        }
    }

    false
}

/// Safely closes a single duplicate tab inside a multi-tab Windows 11 File Explorer window
/// using UI Automation (`CloseButton` `InvokePattern`).
///
/// Safety verification performed right before invoking Close:
/// 1. Selects the candidate `TabItem` and confirms `active_shell_tab_hwnd(cabinet_hwnd) == target_tab_hwnd`.
/// 2. Re-enumerates `IShellWindows` and confirms `target_tab_hwnd` still resolves to `expected_key`.
/// 3. Confirms at least one *other* distinct open tab/window still displays `expected_key`.
pub fn close_tab_safely(
    cabinet_hwnd: isize,
    target_tab_hwnd: isize,
    expected_title: &str,
    expected_key: &str,
) -> bool {
    if cabinet_hwnd == 0 || target_tab_hwnd == 0 {
        return false;
    }

    let Ok(uia): windows::core::Result<IUIAutomation> =
        (unsafe { CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER) })
    else {
        return false;
    };

    let Some(items) = find_tab_items(&uia, cabinet_hwnd) else {
        return false;
    };

    // Need at least 2 tabs in UIA so closing a tab never closes the entire window unexpectedly.
    if items.len() < 2 {
        return false;
    }

    let mut ordered_indices: Vec<usize> = items
        .iter()
        .enumerate()
        .filter(|(_, (_, name))| {
            !expected_title.is_empty() && name.eq_ignore_ascii_case(expected_title)
        })
        .map(|(i, _)| i)
        .collect();

    for i in 0..items.len() {
        if !ordered_indices.contains(&i) {
            ordered_indices.push(i);
        }
    }

    for idx in ordered_indices {
        let (ref elem, _) = items[idx];
        if !select_uia_tab_element(elem) {
            continue;
        }
        std::thread::sleep(Duration::from_millis(90));

        if active_shell_tab_hwnd(cabinet_hwnd) != target_tab_hwnd {
            continue;
        }

        // Final IShellWindows re-verification before clicking CloseButton.
        let Ok(snapshot) = enumerate_explorer_windows() else {
            return false;
        };

        let target_still_matches = snapshot.iter().any(|e| {
            e.hwnd == cabinet_hwnd
                && e.tab_hwnd == target_tab_hwnd
                && e.identity.comparison_key().as_deref() == Some(expected_key)
        });

        let other_copy_exists = snapshot.iter().any(|e| {
            (e.hwnd != cabinet_hwnd || e.tab_hwnd != target_tab_hwnd)
                && e.identity.comparison_key().as_deref() == Some(expected_key)
        });

        if !target_still_matches || !other_copy_exists {
            return false;
        }

        return invoke_tab_close_button(&uia, elem);
    }

    false
}
