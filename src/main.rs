#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod dedup;
mod explorer;
mod layout;
mod normalize;
mod startup;
mod tray;
mod uia_tabs;
mod window;

use std::env;
use std::process;

use windows::Win32::System::Console::{AttachConsole, ATTACH_PARENT_PROCESS};

use crate::dedup::count_tabs_per_hwnd;
use crate::explorer::{
    arrange_windows_side_by_side, combine_windows_into_tabs, dedup_all_now,
    enumerate_explorer_windows, run_watch_loop, ComGuard,
};
use crate::tray::run_tray_loop;
use crate::window::run_taskbar_window;

fn print_usage() {
    println!(
        "explorer-dedupe {} — Prevent duplicate Windows 11 File Explorer windows\n\
         \n\
         USAGE:\n\
           explorer-dedupe [MODE]\n\
         \n\
         MODES:\n\
           (no args)              Run as a lightweight Windows taskbar app (default)\n\
           --minimized            Start the taskbar app minimized on the taskbar\n\
           --tray                 Run silently in the system tray instead of the taskbar\n\
           --watch                Watch in the terminal with live log output (Ctrl+C to stop)\n\
           --list                 List open File Explorer windows, tab counts, and normalized paths\n\
           --dedup-now            Close existing duplicate single-tab Explorer windows once\n\
           --dedup-now --dry-run  Preview which duplicate windows would be closed without closing them\n\
           --arrange              Arrange open File Explorer windows side by side\n\
           --combine-tabs         Combine single-tab File Explorer windows into one tabbed window\n\
           --help, -h             Show this help message",
        env!("CARGO_PKG_VERSION")
    );
}

fn run_list() -> windows::core::Result<()> {
    let entries = enumerate_explorer_windows()?;
    let tab_counts = count_tabs_per_hwnd(&entries);

    println!(
        "Found {} Explorer tab/window entr{} across {} window(s):",
        entries.len(),
        if entries.len() == 1 { "y" } else { "ies" },
        tab_counts.len()
    );
    println!("{:<12} {:<6} {:<10} {}", "HWND", "TABS", "KIND", "FOLDER");
    println!("{}", "-".repeat(78));

    for e in &entries {
        let tabs = tab_counts.get(&e.hwnd).copied().unwrap_or(0);
        let kind = match &e.identity {
            normalize::FolderIdentity::FileSystem { .. } => "fs",
            normalize::FolderIdentity::Virtual { .. } => "virtual",
            normalize::FolderIdentity::Unknown => "unknown",
        };
        println!(
            "{:<12} {:<6} {:<10} {}",
            e.hwnd,
            tabs,
            kind,
            e.identity.display_label()
        );
    }

    Ok(())
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let is_tray_mode = args.iter().any(|a| a == "--tray");
    let is_minimized = args.iter().any(|a| a == "--minimized");
    let is_window_mode =
        args.is_empty() || (args.len() == 1 && is_minimized) || args.iter().any(|a| a == "--window");

    // In release GUI subsystem builds, attach to the parent console when CLI flags are used.
    if !is_window_mode && !is_tray_mode {
        unsafe {
            let _ = AttachConsole(ATTACH_PARENT_PROCESS);
        }
    }

    if args.iter().any(|a| a == "--help" || a == "-h") {
        print_usage();
        return;
    }

    let _com = match ComGuard::init_sta() {
        Ok(g) => g,
        Err(e) => {
            eprintln!("Failed to initialize COM (STA): {e}");
            process::exit(1);
        }
    };

    let result = if is_window_mode {
        run_taskbar_window(is_minimized)
    } else if is_tray_mode {
        run_tray_loop()
    } else if args.iter().any(|a| a == "--list") {
        run_list()
    } else if args.iter().any(|a| a == "--dedup-now") {
        let dry_run = args.iter().any(|a| a == "--dry-run");
        dedup_all_now(dry_run).map(|summary| {
            if !dry_run && summary.closed == 0 && summary.skipped_multi_tab == 0 {
                println!("No duplicate File Explorer windows found.");
            }
        })
    } else if args.iter().any(|a| a == "--arrange") {
        arrange_windows_side_by_side(0).map(|count| {
            println!("Arranged {count} File Explorer window(s) side by side.");
        })
    } else if args.iter().any(|a| a == "--combine-tabs") {
        combine_windows_into_tabs().map(|s| {
            println!(
                "Combined {} window(s) into tabs (deduplicated: {}, skipped multi-tab: {}, failed: {}).",
                s.combined, s.deduplicated, s.skipped_multi_tab, s.skipped_failed
            );
        })
    } else if args.iter().any(|a| a == "--watch") {
        run_watch_loop()
    } else {
        eprintln!("Unknown arguments: {}\n", args.join(" "));
        print_usage();
        process::exit(2);
    };

    if let Err(e) = result {
        eprintln!("Error: {e}");
        process::exit(1);
    }
}
