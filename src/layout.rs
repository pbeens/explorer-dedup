use crate::dedup::ExplorerEntry;

/// Simple integer rectangle representing a screen work area or target window bounds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TileRect {
    pub left: i32,
    pub top: i32,
    pub width: i32,
    pub height: i32,
}

/// Computes comfortable, centered tile rectangles within `work_area` for `count` windows.
///
/// Layout policy (steps up smoothly with window count instead of stretching 1–2 windows full-screen):
/// - `1` window: ~45% width × ~48% height (~1/5 of screen area), centered.
/// - `2` windows: 2 side-by-side columns inside a centered ~76% × ~68% bounding box.
/// - `3` windows: 3 side-by-side columns inside a centered ~92% × ~78% bounding box.
/// - `4+` windows: smart grid (`cols = ceil(sqrt(count))`, `rows = ceil(count / cols)`) inside
///   a centered ~96% × ~94% bounding box, stretching the final row evenly when it has fewer items.
pub fn compute_tile_rects(work_area: TileRect, count: usize) -> Vec<TileRect> {
    if count == 0 || work_area.width <= 0 || work_area.height <= 0 {
        return Vec::new();
    }

    let (width_pct, height_pct) = match count {
        1 => (45, 48),
        2 => (76, 68),
        3 => (92, 78),
        _ => (96, 94),
    };

    let mut box_w = ((work_area.width as i64 * width_pct) / 100) as i32;
    let mut box_h = ((work_area.height as i64 * height_pct) / 100) as i32;

    // Ensure usable minimums on smaller displays without exceeding work_area.
    if count == 1 {
        box_w = box_w.max(640).min(work_area.width);
        box_h = box_h.max(460).min(work_area.height);
    } else {
        box_w = box_w.max(400).min(work_area.width);
        box_h = box_h.max(320).min(work_area.height);
    }

    let container = TileRect {
        left: work_area.left + (work_area.width - box_w) / 2,
        top: work_area.top + (work_area.height - box_h) / 2,
        width: box_w,
        height: box_h,
    };

    let (cols, rows) = if count <= 3 {
        (count, 1)
    } else {
        let cols = (count as f64).sqrt().ceil() as usize;
        let rows = (count + cols - 1) / cols;
        (cols, rows)
    };

    let mut rects = Vec::with_capacity(count);
    let mut remaining = count;

    for row in 0..rows {
        let items_in_row = remaining.min(cols);
        remaining -= items_in_row;

        let y0 = container.top + ((row as i64 * container.height as i64) / rows as i64) as i32;
        let y1 =
            container.top + (((row + 1) as i64 * container.height as i64) / rows as i64) as i32;
        let row_h = (y1 - y0).max(1);

        for col in 0..items_in_row {
            let x0 = container.left
                + ((col as i64 * container.width as i64) / items_in_row as i64) as i32;
            let x1 = container.left
                + (((col + 1) as i64 * container.width as i64) / items_in_row as i64) as i32;
            let col_w = (x1 - x0).max(1);

            rects.push(TileRect {
                left: x0,
                top: y0,
                width: col_w,
                height: row_h,
            });
        }
    }

    rects
}

/// Formats an `ExplorerEntry` for display in the interactive open-windows search list.
pub fn format_entry_label(entry: &ExplorerEntry) -> String {
    let display = entry.identity.display_label();
    let title = entry.title.trim();

    if title.is_empty() || title.eq_ignore_ascii_case(display) {
        display.to_string()
    } else {
        format!("{title}  —  {display}")
    }
}

/// Returns indices of `entries` matching all whitespace-separated query terms
/// (case-insensitive) against either the window title or full folder path.
pub fn filter_entry_indices(entries: &[ExplorerEntry], query: &str) -> Vec<usize> {
    let terms: Vec<String> = query
        .split_whitespace()
        .map(|t| t.to_lowercase())
        .collect();

    if terms.is_empty() {
        return (0..entries.len()).collect();
    }

    entries
        .iter()
        .enumerate()
        .filter_map(|(idx, entry)| {
            let haystack = format!(
                "{} {}",
                entry.title.to_lowercase(),
                entry.identity.display_label().to_lowercase()
            );
            if terms.iter().all(|term| haystack.contains(term.as_str())) {
                Some(idx)
            } else {
                None
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::normalize::FolderIdentity;

    fn sample_work_area() -> TileRect {
        TileRect {
            left: 0,
            top: 0,
            width: 2000,
            height: 1000,
        }
    }

    #[test]
    fn centers_single_window_at_modest_screen_fraction() {
        let one = compute_tile_rects(sample_work_area(), 1);
        assert_eq!(one.len(), 1);
        // 45% width (900) x 48% height (480) = 21.6% of screen area, centered
        assert_eq!(
            one[0],
            TileRect {
                left: 550,
                top: 260,
                width: 900,
                height: 480,
            }
        );
    }

    #[test]
    fn tiles_two_and_three_windows_side_by_side_centered() {
        let two = compute_tile_rects(sample_work_area(), 2);
        assert_eq!(two.len(), 2);
        // 76% width = 1520 -> 760 each, centered at left=240; 68% height = 680, top=160
        assert_eq!(
            two[0],
            TileRect {
                left: 240,
                top: 160,
                width: 760,
                height: 680,
            }
        );
        assert_eq!(
            two[1],
            TileRect {
                left: 1000,
                top: 160,
                width: 760,
                height: 680,
            }
        );

        let three = compute_tile_rects(sample_work_area(), 3);
        assert_eq!(three.len(), 3);
        assert_eq!(three[0].top, three[2].top);
        assert!(three[0].left > 0);
        assert_eq!(three[0].left + three[0].width, three[1].left);
        assert_eq!(three[1].left + three[1].width, three[2].left);
    }

    #[test]
    fn tiles_four_and_five_windows_as_smart_grid() {
        let four = compute_tile_rects(sample_work_area(), 4);
        assert_eq!(four.len(), 4);
        assert_eq!(four[0].width, four[1].width);
        assert_eq!(four[0].height, four[2].height);
        assert_eq!(four[0].top + four[0].height, four[2].top);

        let five = compute_tile_rects(sample_work_area(), 5);
        assert_eq!(five.len(), 5);
        // Bottom row has 2 wider windows spanning the same total width as the top 3
        let top_span = (five[2].left + five[2].width) - five[0].left;
        let bottom_span = (five[4].left + five[4].width) - five[3].left;
        assert_eq!(top_span, bottom_span);
        assert!(five[3].width > five[0].width);
    }

    #[test]
    fn filters_entries_case_insensitively_across_multiple_terms() {
        let entries = vec![
            ExplorerEntry {
                hwnd: 1,
                tab_hwnd: 10,
                title: "docs".into(),
                identity: FolderIdentity::FileSystem {
                    canonical: "d:\\github\\explorer-dedupe\\docs".into(),
                    display: "D:\\GitHub\\explorer-dedupe\\docs".into(),
                },
            },
            ExplorerEntry {
                hwnd: 2,
                tab_hwnd: 20,
                title: "Home".into(),
                identity: FolderIdentity::Virtual {
                    parsing_name: "::{f874310e-b6b7-47dc-bc84-b9e6b38f5903}".into(),
                    display: "Home".into(),
                },
            },
        ];

        assert_eq!(filter_entry_indices(&entries, ""), vec![0, 1]);
        assert_eq!(filter_entry_indices(&entries, "github docs"), vec![0]);
        assert_eq!(filter_entry_indices(&entries, "HOME"), vec![1]);
        assert_eq!(filter_entry_indices(&entries, "nonexistent"), Vec::<usize>::new());
    }
}
