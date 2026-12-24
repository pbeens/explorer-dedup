use std::collections::HashMap;

use crate::normalize::FolderIdentity;

/// Snapshot of a single `IShellWindows` File Explorer entry (one tab in a `CabinetWClass` window).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExplorerEntry {
    /// Top-level `CabinetWClass` window handle.
    pub hwnd: isize,
    /// Tab-level `ShellTabWindowClass` handle (0 if unavailable).
    pub tab_hwnd: isize,
    /// Human-readable title / location name.
    pub title: String,
    /// Normalized folder identity.
    pub identity: FolderIdentity,
}

/// Whether the duplicate should be removed by closing a single-tab window (`WM_CLOSE`)
/// or by closing an individual tab inside a multi-tab window (UI Automation `CloseButton`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CloseTarget {
    SingleTabWindow,
    TabInMultiTabWindow,
}

/// Authorized deduplication action: activate `keep_hwnd` (and select `keep_tab_hwnd`),
/// then safely close `close_hwnd` / `close_tab_hwnd`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DedupAction {
    pub keep_hwnd: isize,
    pub keep_tab_hwnd: isize,
    pub keep_title: String,
    pub close_hwnd: isize,
    pub close_tab_hwnd: isize,
    pub close_title: String,
    pub close_target: CloseTarget,
    pub comparison_key: String,
    pub folder_display: String,
}

/// Reasons a detected duplicate was intentionally skipped to preserve the safety invariant.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DedupSkip {
    /// The duplicate window contains multiple tabs and could not be closed at window level.
    MultiTabWindow {
        hwnd: isize,
        tab_count: usize,
        folder_display: String,
    },
}

/// Counts how many `IShellWindows` entries (tabs) belong to each top-level `CabinetWClass` HWND.
pub fn count_tabs_per_hwnd(snapshot: &[ExplorerEntry]) -> HashMap<isize, usize> {
    let mut counts = HashMap::new();
    for entry in snapshot {
        *counts.entry(entry.hwnd).or_insert(0) += 1;
    }
    counts
}

/// Evaluates whether a newly opened window (`new_hwnd`) duplicates an existing window or tab in `snapshot`.
///
/// Safety invariants:
/// - Never matches `FolderIdentity::Unknown`.
/// - Never authorizes sending `WM_CLOSE` to a window with `tab_count != 1`.
/// - Never closes `keep_hwnd` or a window displaying a different folder.
pub fn plan_dedup_for_new_window(
    snapshot: &[ExplorerEntry],
    new_hwnd: isize,
) -> (Option<DedupAction>, Option<DedupSkip>) {
    let tab_counts = count_tabs_per_hwnd(snapshot);
    let new_tab_count = tab_counts.get(&new_hwnd).copied().unwrap_or(0);
    if new_tab_count == 0 {
        return (None, None);
    }

    let new_entry = match snapshot.iter().find(|e| e.hwnd == new_hwnd) {
        Some(e) => e,
        None => return (None, None),
    };

    let key = match new_entry.identity.comparison_key() {
        Some(k) => k,
        None => return (None, None),
    };

    // Look for an existing different window (including any tab inside a multi-tab window)
    // showing the same folder.
    let existing = snapshot
        .iter()
        .find(|e| e.hwnd != new_hwnd && e.identity.comparison_key().as_deref() == Some(key.as_str()));

    let existing = match existing {
        Some(e) => e,
        None => return (None, None),
    };

    // Critical safety gate: never send WM_CLOSE to a multi-tab Explorer window.
    if new_tab_count > 1 {
        return (
            None,
            Some(DedupSkip::MultiTabWindow {
                hwnd: new_hwnd,
                tab_count: new_tab_count,
                folder_display: new_entry.identity.display_label().to_string(),
            }),
        );
    }

    (
        Some(DedupAction {
            keep_hwnd: existing.hwnd,
            keep_tab_hwnd: existing.tab_hwnd,
            keep_title: existing.title.clone(),
            close_hwnd: new_hwnd,
            close_tab_hwnd: new_entry.tab_hwnd,
            close_title: new_entry.title.clone(),
            close_target: CloseTarget::SingleTabWindow,
            comparison_key: key,
            folder_display: new_entry.identity.display_label().to_string(),
        }),
        None,
    )
}

/// Plans a one-shot cleanup of all currently open duplicate File Explorer windows **and tabs**.
///
/// For each folder displayed in multiple distinct `(hwnd, tab_hwnd)` entries:
/// - Prefers keeping an entry inside a multi-tab window if one exists; otherwise keeps the first entry.
/// - Schedules `CloseTarget::SingleTabWindow` (`WM_CLOSE`) for duplicate single-tab windows.
/// - Schedules `CloseTarget::TabInMultiTabWindow` (UIA single-tab close) for duplicate tabs inside
///   a multi-tab window (including duplicate tabs inside the *same* window).
pub fn plan_dedup_all(snapshot: &[ExplorerEntry]) -> (Vec<DedupAction>, Vec<DedupSkip>) {
    let tab_counts = count_tabs_per_hwnd(snapshot);

    // Group all resolved tab entries by folder comparison key, preserving snapshot order.
    let mut order: Vec<String> = Vec::new();
    let mut groups: HashMap<String, Vec<&ExplorerEntry>> = HashMap::new();

    for entry in snapshot {
        let Some(key) = entry.identity.comparison_key() else {
            continue;
        };

        let group = groups.entry(key.clone()).or_insert_with(|| {
            order.push(key.clone());
            Vec::new()
        });

        let already_in_group = group
            .iter()
            .any(|e| e.hwnd == entry.hwnd && e.tab_hwnd == entry.tab_hwnd);
        if !already_in_group {
            group.push(entry);
        }
    }

    let mut actions = Vec::new();
    let mut skips = Vec::new();

    for key in order {
        let Some(group) = groups.get(&key) else {
            continue;
        };
        if group.len() < 2 {
            continue;
        }

        // Prefer keeping an entry inside a multi-tab window if present; else keep the first entry.
        let keep = group
            .iter()
            .copied()
            .find(|e| tab_counts.get(&e.hwnd).copied().unwrap_or(0) > 1)
            .unwrap_or(group[0]);

        for &entry in group {
            if entry.hwnd == keep.hwnd && entry.tab_hwnd == keep.tab_hwnd {
                continue;
            }
            let tabs = tab_counts.get(&entry.hwnd).copied().unwrap_or(0);
            if tabs == 1 {
                actions.push(DedupAction {
                    keep_hwnd: keep.hwnd,
                    keep_tab_hwnd: keep.tab_hwnd,
                    keep_title: keep.title.clone(),
                    close_hwnd: entry.hwnd,
                    close_tab_hwnd: entry.tab_hwnd,
                    close_title: entry.title.clone(),
                    close_target: CloseTarget::SingleTabWindow,
                    comparison_key: key.clone(),
                    folder_display: entry.identity.display_label().to_string(),
                });
            } else if tabs > 1 {
                if entry.tab_hwnd != 0 {
                    actions.push(DedupAction {
                        keep_hwnd: keep.hwnd,
                        keep_tab_hwnd: keep.tab_hwnd,
                        keep_title: keep.title.clone(),
                        close_hwnd: entry.hwnd,
                        close_tab_hwnd: entry.tab_hwnd,
                        close_title: entry.title.clone(),
                        close_target: CloseTarget::TabInMultiTabWindow,
                        comparison_key: key.clone(),
                        folder_display: entry.identity.display_label().to_string(),
                    });
                } else {
                    skips.push(DedupSkip::MultiTabWindow {
                        hwnd: entry.hwnd,
                        tab_count: tabs,
                        folder_display: entry.identity.display_label().to_string(),
                    });
                }
            }
        }
    }

    (actions, skips)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fs_entry(hwnd: isize, tab_hwnd: isize, path: &str) -> ExplorerEntry {
        ExplorerEntry {
            hwnd,
            tab_hwnd,
            title: path.to_string(),
            identity: FolderIdentity::FileSystem {
                canonical: path.to_lowercase(),
                display: path.to_string(),
            },
        }
    }

    #[test]
    fn new_window_duplicate_activates_original_and_closes_new() {
        let snapshot = vec![
            fs_entry(100, 1001, "D:\\GitHub\\explorer-dedupe"),
            fs_entry(200, 2001, "d:\\github\\explorer-dedupe"),
        ];

        let (action, skip) = plan_dedup_for_new_window(&snapshot, 200);
        assert!(skip.is_none());
        let action = action.expect("expected dedup action");
        assert_eq!(action.keep_hwnd, 100);
        assert_eq!(action.keep_tab_hwnd, 1001);
        assert_eq!(action.close_hwnd, 200);
        assert_eq!(action.close_target, CloseTarget::SingleTabWindow);
    }

    #[test]
    fn different_folders_produce_no_action() {
        let snapshot = vec![
            fs_entry(100, 1001, "D:\\GitHub\\explorer-dedupe"),
            fs_entry(200, 2001, "D:\\Pictures"),
        ];

        let (action, skip) = plan_dedup_for_new_window(&snapshot, 200);
        assert!(action.is_none());
        assert!(skip.is_none());
    }

    #[test]
    fn never_closes_multi_tab_duplicate_window_with_wm_close() {
        let snapshot = vec![
            fs_entry(100, 1001, "D:\\Pictures"),
            fs_entry(200, 2001, "D:\\Pictures"),
            fs_entry(200, 2002, "D:\\Documents"),
        ];

        let (action, skip) = plan_dedup_for_new_window(&snapshot, 200);
        assert!(action.is_none());
        assert_eq!(
            skip,
            Some(DedupSkip::MultiTabWindow {
                hwnd: 200,
                tab_count: 2,
                folder_display: "D:\\Pictures".to_string(),
            })
        );
    }

    #[test]
    fn unknown_folders_are_never_matched_or_closed() {
        let snapshot = vec![
            ExplorerEntry {
                hwnd: 100,
                tab_hwnd: 1001,
                title: "Unknown".into(),
                identity: FolderIdentity::Unknown,
            },
            ExplorerEntry {
                hwnd: 200,
                tab_hwnd: 2001,
                title: "Unknown".into(),
                identity: FolderIdentity::Unknown,
            },
        ];

        let (action, skip) = plan_dedup_for_new_window(&snapshot, 200);
        assert!(action.is_none());
        assert!(skip.is_none());

        let (actions, skips) = plan_dedup_all(&snapshot);
        assert!(actions.is_empty());
        assert!(skips.is_empty());
    }

    #[test]
    fn dedup_all_keeps_multi_tab_and_closes_single_tab_duplicates() {
        let snapshot = vec![
            fs_entry(100, 1001, "D:\\Pictures"),
            fs_entry(200, 2001, "D:\\Pictures"),
            fs_entry(200, 2002, "D:\\Docs"),
            fs_entry(300, 3001, "D:\\Pictures"),
        ];

        let (actions, skips) = plan_dedup_all(&snapshot);
        assert!(skips.is_empty());
        assert_eq!(actions.len(), 2);
        assert_eq!(actions[0].keep_hwnd, 200);
        assert_eq!(actions[0].keep_tab_hwnd, 2001);
        assert_eq!(actions[0].close_hwnd, 100);
        assert_eq!(actions[0].close_target, CloseTarget::SingleTabWindow);
        assert_eq!(actions[1].keep_hwnd, 200);
        assert_eq!(actions[1].close_hwnd, 300);
        assert_eq!(actions[1].close_target, CloseTarget::SingleTabWindow);
    }

    #[test]
    fn dedup_all_closes_duplicate_tabs_within_same_multi_tab_window() {
        let snapshot = vec![
            fs_entry(200, 2001, "D:\\Pictures"),
            fs_entry(200, 2002, "D:\\Docs"),
            fs_entry(200, 2003, "D:\\Pictures"),
        ];

        let (actions, skips) = plan_dedup_all(&snapshot);
        assert!(skips.is_empty());
        assert_eq!(actions.len(), 1);
        assert_eq!(actions[0].keep_hwnd, 200);
        assert_eq!(actions[0].keep_tab_hwnd, 2001);
        assert_eq!(actions[0].close_hwnd, 200);
        assert_eq!(actions[0].close_tab_hwnd, 2003);
        assert_eq!(actions[0].close_target, CloseTarget::TabInMultiTabWindow);
    }
}
