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

/// Authorized deduplication action: activate `keep_hwnd`, then safely close `close_hwnd`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DedupAction {
    pub keep_hwnd: isize,
    pub close_hwnd: isize,
    pub comparison_key: String,
    pub folder_display: String,
}

/// Reasons a detected duplicate was intentionally skipped to preserve the safety invariant.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DedupSkip {
    /// The duplicate window contains multiple tabs; sending `WM_CLOSE` would close unrelated folders.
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

/// Evaluates whether a newly opened window (`new_hwnd`) duplicates an existing window in `snapshot`.
///
/// Safety invariants:
/// - Never matches `FolderIdentity::Unknown`.
/// - Never authorizes closing a window with `tab_count != 1`.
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

    // Look for an existing different window showing the same folder.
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
            close_hwnd: new_hwnd,
            comparison_key: key,
            folder_display: new_entry.identity.display_label().to_string(),
        }),
        None,
    )
}

/// Plans a one-shot cleanup of all currently open duplicate File Explorer windows.
///
/// For each folder displayed in multiple distinct `CabinetWClass` windows:
/// - Prefers keeping a multi-tab window if one exists; otherwise keeps the first window encountered.
/// - Schedules `WM_CLOSE` for each other single-tab window showing that folder.
/// - Records `DedupSkip::MultiTabWindow` for any other multi-tab window (never closes it).
pub fn plan_dedup_all(snapshot: &[ExplorerEntry]) -> (Vec<DedupAction>, Vec<DedupSkip>) {
    let tab_counts = count_tabs_per_hwnd(snapshot);

    // Group unique HWNDs by folder comparison key, preserving snapshot order.
    let mut order: Vec<String> = Vec::new();
    let mut groups: HashMap<String, (String, Vec<isize>)> = HashMap::new();

    for entry in snapshot {
        let Some(key) = entry.identity.comparison_key() else {
            continue;
        };

        let group = groups.entry(key.clone()).or_insert_with(|| {
            order.push(key.clone());
            (entry.identity.display_label().to_string(), Vec::new())
        });

        if !group.1.contains(&entry.hwnd) {
            group.1.push(entry.hwnd);
        }
    }

    let mut actions = Vec::new();
    let mut skips = Vec::new();

    for key in order {
        let Some((display, hwnds)) = groups.get(&key) else {
            continue;
        };
        if hwnds.len() < 2 {
            continue;
        }

        // Prefer keeping a multi-tab window if present, else keep the first HWND.
        let keep_hwnd = hwnds
            .iter()
            .copied()
            .find(|h| tab_counts.get(h).copied().unwrap_or(0) > 1)
            .unwrap_or(hwnds[0]);

        for &hwnd in hwnds {
            if hwnd == keep_hwnd {
                continue;
            }
            let tabs = tab_counts.get(&hwnd).copied().unwrap_or(0);
            if tabs == 1 {
                actions.push(DedupAction {
                    keep_hwnd,
                    close_hwnd: hwnd,
                    comparison_key: key.clone(),
                    folder_display: display.clone(),
                });
            } else if tabs > 1 {
                skips.push(DedupSkip::MultiTabWindow {
                    hwnd,
                    tab_count: tabs,
                    folder_display: display.clone(),
                });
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
        assert_eq!(action.close_hwnd, 200);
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
    fn never_closes_multi_tab_duplicate_window() {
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
        assert_eq!(actions[0].close_hwnd, 100);
        assert_eq!(actions[1].keep_hwnd, 200);
        assert_eq!(actions[1].close_hwnd, 300);
    }
}
