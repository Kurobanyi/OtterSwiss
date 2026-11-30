use std::cmp::Reverse;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};

use dioxus::prelude::*;

use crate::core::analyzer::duplicates::{apply_selection_strategy, find_duplicate_groups};
use crate::core::analyzer::recycle::{move_to_recycle_bin, preview_recycle};
use crate::core::analyzer::scanner::scan_directory_tree;
use crate::core::analyzer::{
    DirNode, DuplicateFile, DuplicateGroup, RecyclePreview, ScannedFileInfo, SelectionStrategy,
};
use crate::core::sys_tools::open_folder_in_explorer;
use crate::ui::components::{ConfirmDialog, EmptyState, ProgressBar, StatusBanner, Tone};
use crate::ui::i18n::{Lang, Msg, strings};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ActiveSubTab {
    Space,
    Duplicates,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SortBy {
    Size,
    Name,
    Items,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SpaceViewMode {
    List,
    Treemap,
}

#[derive(Clone, Copy, PartialEq)]
struct AnalyzerSignals {
    is_scanning: Signal<bool>,
    is_hashing: Signal<bool>,
    has_searched_dups: Signal<bool>,
    status_msg: Signal<Option<(Msg, Tone)>>,
    progress_files: Signal<u64>,
    progress_dirs: Signal<u64>,
    progress_bytes: Signal<u64>,
    hash_done: Signal<usize>,
    hash_total: Signal<usize>,
    root_node: Signal<Option<DirNode>>,
    scanned_files: Signal<Vec<ScannedFileInfo>>,
    duplicate_groups: Signal<Vec<DuplicateGroup>>,
    pending_recycle_preview: Signal<Option<RecyclePreview>>,
}

#[derive(Clone)]
struct TreemapRect {
    node: DirNode,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    pct: u8,
    fill_opacity: &'static str,
}

fn fmt_size(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = KB * 1024.0;
    const GB: f64 = MB * 1024.0;
    const TB: f64 = GB * 1024.0;
    let b = bytes as f64;
    if b >= TB {
        format!("{:.2} TB", b / TB)
    } else if b >= GB {
        format!("{:.2} GB", b / GB)
    } else if b >= MB {
        format!("{:.1} MB", b / MB)
    } else if b >= KB {
        format!("{:.0} KB", b / KB)
    } else {
        format!("{bytes} B")
    }
}

fn available_system_drives() -> Vec<String> {
    let mut drives = Vec::new();
    for letter in b'C'..=b'Z' {
        let root = format!("{}:\\", letter as char);
        if Path::new(&root).exists() {
            drives.push(root);
        }
    }
    if drives.is_empty() {
        drives.push(r"C:\".to_string());
    }
    drives
}

fn is_system_folder_path(path: &Path) -> bool {
    let lower = path.to_string_lossy().to_ascii_lowercase();
    lower.contains(r":\windows\")
        || lower.contains(r":\program files\")
        || lower.contains(r":\program files (x86)\")
        || lower.contains(r":\programdata\microsoft\")
        || lower.contains(r":\$recycle.bin\")
        || lower.contains(r":\system volume information\")
}

fn sorted_children(children: &[DirNode], sort_by: SortBy) -> Vec<DirNode> {
    let mut out = children.to_vec();
    match sort_by {
        SortBy::Size => out.sort_by_key(|a| Reverse(a.total_size_bytes)),
        SortBy::Name => out.sort_by_key(|a| a.name.to_lowercase()),
        SortBy::Items => out.sort_by_key(|a| Reverse(a.file_count)),
    }
    out
}

fn compute_treemap_rects(
    nodes: &[DirNode],
    parent_total: u64,
    total_w: f64,
    total_h: f64,
) -> Vec<TreemapRect> {
    let mut top: Vec<DirNode> = nodes
        .iter()
        .filter(|n| n.total_size_bytes > 0)
        .take(18)
        .cloned()
        .collect();
    top.sort_by_key(|a| Reverse(a.total_size_bytes));
    let sum_top: u64 = top.iter().map(|n| n.total_size_bytes).sum();
    if sum_top == 0 {
        return Vec::new();
    }

    let opacities = ["0.34", "0.26", "0.20", "0.15"];
    let mut out = Vec::with_capacity(top.len());
    let mut rx = 0.0;
    let mut ry = 0.0;
    let mut rw = total_w;
    let mut rh = total_h;
    let mut remaining = sum_top as f64;

    for (idx, node) in top.into_iter().enumerate() {
        let share = (node.total_size_bytes as f64 / remaining).clamp(0.0, 1.0);
        let pct = if parent_total > 0 {
            ((node.total_size_bytes as f64 / parent_total as f64) * 100.0)
                .round()
                .clamp(0.0, 100.0) as u8
        } else {
            0
        };
        let horiz = rw >= rh;
        let (bx, by, bw, bh) = if horiz {
            let w = rw * share;
            let rect = (rx, ry, w, rh);
            rx += w;
            rw = (rw - w).max(0.0);
            rect
        } else {
            let h = rh * share;
            let rect = (rx, ry, rw, h);
            ry += h;
            rh = (rh - h).max(0.0);
            rect
        };
        remaining = (remaining - node.total_size_bytes as f64).max(1.0);
        if bw >= 8.0 && bh >= 8.0 {
            out.push(TreemapRect {
                node,
                x: bx,
                y: by,
                w: bw,
                h: bh,
                pct,
                fill_opacity: opacities[idx % opacities.len()],
            });
        }
    }
    out
}

fn trigger_space_scan(
    target_path: PathBuf,
    cancel_flag: Arc<AtomicBool>,
    mut sig: AnalyzerSignals,
) {
    sig.is_scanning.set(true);
    sig.status_msg.set(None);
    sig.progress_files.set(0);
    sig.progress_dirs.set(0);
    sig.progress_bytes.set(0);
    sig.root_node.set(None);
    sig.scanned_files.set(Vec::new());
    sig.duplicate_groups.set(Vec::new());
    sig.has_searched_dups.set(false);

    let c_files = Arc::new(AtomicU64::new(0));
    let c_dirs = Arc::new(AtomicU64::new(0));
    let c_bytes = Arc::new(AtomicU64::new(0));

    let poll_files = Arc::clone(&c_files);
    let poll_dirs = Arc::clone(&c_dirs);
    let poll_bytes = Arc::clone(&c_bytes);
    spawn(async move {
        loop {
            if !*sig.is_scanning.read() {
                break;
            }
            sig.progress_files.set(poll_files.load(Ordering::Relaxed));
            sig.progress_dirs.set(poll_dirs.load(Ordering::Relaxed));
            sig.progress_bytes.set(poll_bytes.load(Ordering::Relaxed));
            tokio::time::sleep(std::time::Duration::from_millis(150)).await;
        }
    });

    spawn(async move {
        let cancel_scan = Arc::clone(&cancel_flag);
        let scan_res = tokio::task::spawn_blocking(move || {
            let cb = move |p: &crate::core::analyzer::ScanProgress| {
                c_files.store(p.files_scanned, Ordering::Relaxed);
                c_dirs.store(p.dirs_scanned, Ordering::Relaxed);
                c_bytes.store(p.bytes_scanned, Ordering::Relaxed);
            };
            scan_directory_tree(&target_path, &cancel_scan, Some(&cb))
        })
        .await;

        match scan_res {
            Ok(Ok((tree, file_list))) => {
                sig.progress_files.set(tree.file_count);
                sig.progress_dirs.set(tree.dir_count);
                sig.progress_bytes.set(tree.total_size_bytes);
                sig.root_node.set(Some(tree));
                sig.scanned_files.set(file_list);
            }
            Ok(Err(crate::core::error::CoreError::Cancelled)) => {
                sig.status_msg.set(Some((
                    Msg::new(|is_en| strings(is_en).analyzer.scan_cancelled.to_string()),
                    Tone::Warning,
                )));
            }
            Ok(Err(e)) => {
                sig.status_msg.set(Some((Msg::from(e), Tone::Danger)));
            }
            Err(e) => {
                sig.status_msg
                    .set(Some((Msg::plain(e.to_string()), Tone::Danger)));
            }
        }

        sig.is_scanning.set(false);
    });
}

fn trigger_duplicate_search(
    skip_system: bool,
    cancel_hash: Arc<AtomicBool>,
    mut sig: AnalyzerSignals,
) {
    sig.is_hashing.set(true);
    sig.status_msg.set(None);
    sig.hash_done.set(0);
    sig.hash_total.set(0);
    sig.duplicate_groups.set(Vec::new());

    let files_snapshot: Vec<ScannedFileInfo> = if skip_system {
        sig.scanned_files
            .read()
            .iter()
            .filter(|f| !is_system_folder_path(&f.path))
            .cloned()
            .collect()
    } else {
        sig.scanned_files.read().clone()
    };

    let c_done = Arc::new(AtomicUsize::new(0));
    let c_total = Arc::new(AtomicUsize::new(0));
    let poll_done = Arc::clone(&c_done);
    let poll_total = Arc::clone(&c_total);
    spawn(async move {
        loop {
            if !*sig.is_hashing.read() {
                break;
            }
            sig.hash_done.set(poll_done.load(Ordering::Relaxed));
            sig.hash_total.set(poll_total.load(Ordering::Relaxed));
            tokio::time::sleep(std::time::Duration::from_millis(150)).await;
        }
    });

    spawn(async move {
        let res = tokio::task::spawn_blocking(move || {
            let cb = |done: usize, total: usize| {
                c_done.store(done, Ordering::Relaxed);
                c_total.store(total, Ordering::Relaxed);
            };
            find_duplicate_groups(&files_snapshot, &cancel_hash, Some(&cb))
        })
        .await;

        match res {
            Ok(Ok(mut groups)) => {
                apply_selection_strategy(&mut groups, SelectionStrategy::KeepOldest);
                sig.duplicate_groups.set(groups);
                sig.has_searched_dups.set(true);
            }
            Ok(Err(crate::core::error::CoreError::Cancelled)) => {
                sig.status_msg.set(Some((
                    Msg::new(|is_en| strings(is_en).analyzer.duplicates_cancelled.to_string()),
                    Tone::Warning,
                )));
            }
            Ok(Err(e)) => {
                sig.status_msg.set(Some((Msg::from(e), Tone::Danger)));
            }
            Err(e) => {
                sig.status_msg
                    .set(Some((Msg::plain(e.to_string()), Tone::Danger)));
            }
        }

        sig.is_hashing.set(false);
    });
}

fn execute_recycle_selected(mut sig: AnalyzerSignals, preview: RecyclePreview) {
    spawn(async move {
        let res =
            tokio::task::spawn_blocking(move || move_to_recycle_bin(&preview.target_paths)).await;

        match res {
            Ok(Ok(recycle_res)) => {
                let recycled_n = recycle_res.recycled_count;
                let freed_txt = fmt_size(recycle_res.freed_bytes);

                sig.status_msg.set(Some((
                    Msg::new(move |is_en| {
                        (strings(is_en).analyzer.recycle_success)(&recycled_n, &freed_txt)
                    }),
                    Tone::Success,
                )));

                let mut current_groups = sig.duplicate_groups.read().clone();
                for group in &mut current_groups {
                    group.files.retain(|f| !f.is_selected);
                }
                current_groups.retain(|g| g.files.len() >= 2);
                sig.duplicate_groups.set(current_groups);
            }
            Ok(Err(e)) => {
                sig.status_msg.set(Some((Msg::from(e), Tone::Danger)));
            }
            Err(e) => {
                sig.status_msg
                    .set(Some((Msg::plain(e.to_string()), Tone::Danger)));
            }
        }
    });
}

#[component]
pub fn AnalyzerView() -> Element {
    let en = use_context::<Signal<Lang>>().read().is_en();
    let txt = strings(en).analyzer;

    let system_drives = use_hook(available_system_drives);
    let mut selected_drive = use_signal(|| {
        system_drives
            .first()
            .cloned()
            .unwrap_or_else(|| r"C:\".into())
    });
    let mut active_subtab = use_signal(|| ActiveSubTab::Space);
    let mut sort_by = use_signal(|| SortBy::Size);
    let mut space_mode = use_signal(|| SpaceViewMode::List);
    let mut skip_system = use_signal(|| true);

    let is_scanning = use_signal(|| false);
    let is_hashing = use_signal(|| false);
    let has_searched_dups = use_signal(|| false);
    let status_msg = use_signal(|| None::<(Msg, Tone)>);
    let progress_files = use_signal(|| 0u64);
    let progress_dirs = use_signal(|| 0u64);
    let progress_bytes = use_signal(|| 0u64);
    let hash_done = use_signal(|| 0usize);
    let hash_total = use_signal(|| 0usize);
    let root_node = use_signal(|| None::<DirNode>);
    let scanned_files = use_signal(Vec::<ScannedFileInfo>::new);
    let mut nav_stack = use_signal(Vec::<DirNode>::new);
    let mut duplicate_groups = use_signal(Vec::<DuplicateGroup>::new);
    let mut pending_recycle_preview = use_signal(|| None::<RecyclePreview>);

    let cancel_scan_flag = use_hook(|| Arc::new(AtomicBool::new(false)));
    let cancel_hash_flag = use_hook(|| Arc::new(AtomicBool::new(false)));

    let sig = AnalyzerSignals {
        is_scanning,
        is_hashing,
        has_searched_dups,
        status_msg,
        progress_files,
        progress_dirs,
        progress_bytes,
        hash_done,
        hash_total,
        root_node,
        scanned_files,
        duplicate_groups,
        pending_recycle_preview,
    };

    let scanning_now = is_scanning();
    let hashing_now = is_hashing();
    let root_opt = root_node();
    let current_view_node = nav_stack
        .read()
        .last()
        .cloned()
        .or_else(|| root_opt.clone());

    let (total_selected_files, total_selected_bytes) = {
        let mut count = 0usize;
        let mut bytes = 0u64;
        for g in duplicate_groups.read().iter() {
            for f in &g.files {
                if f.is_selected {
                    count += 1;
                    bytes = bytes.saturating_add(f.size_bytes);
                }
            }
        }
        (count, bytes)
    };

    let scan_msg = (txt.scanning_progress)(
        &progress_files(),
        &progress_dirs(),
        &fmt_size(progress_bytes()),
    );
    let hash_msg = (txt.hashing_progress)(&hash_done(), &hash_total());

    let confirm_modal_info = pending_recycle_preview().map(|p| {
        let desc = (txt.confirm_recycle_desc)(&p.file_count, &fmt_size(p.total_freed_bytes));
        (p, desc)
    });

    rsx! {
        div { class: "content-body",
            if let Some((msg, tone)) = status_msg() {
                StatusBanner {
                    tone: tone,
                    text: msg.text(en),
                }
            }

            div { class: "tl-panel",
                div { class: "tl-toolbar wrap",
                    div { class: "row",
                        span { class: "fw-semibold", "{txt.select_drive}" }
                        select {
                            class: "input",
                            disabled: scanning_now || hashing_now,
                            value: "{selected_drive()}",
                            onchange: move |ev| selected_drive.set(ev.value()),
                            for d in &system_drives {
                                option { key: "{d}", value: "{d}", "{d}" }
                            }
                        }
                    }
                    div { class: "row-actions",
                        if scanning_now {
                            button {
                                class: "btn btn-sm btn-danger",
                                onclick: move |_| {
                                    cancel_scan_flag.store(true, Ordering::Release);
                                },
                                span { class: "fluent-icon", "aria-hidden": "true", "\u{E711} " }
                                "{txt.btn_cancel}"
                            }
                        } else {
                            button {
                                class: "btn btn-sm btn-primary",
                                disabled: hashing_now,
                                onclick: move |_| {
                                    cancel_scan_flag.store(false, Ordering::Release);
                                    let path = PathBuf::from(selected_drive());
                                    nav_stack.write().clear();
                                    trigger_space_scan(path, Arc::clone(&cancel_scan_flag), sig);
                                },
                                span { class: "fluent-icon", "aria-hidden": "true", "\u{E721} " }
                                "{txt.btn_scan}"
                            }
                        }
                    }
                }

                if scanning_now {
                    div { class: "text-xs text-muted",
                        span { class: "fluent-icon", "aria-hidden": "true", "\u{E895} " }
                        "{scan_msg}"
                    }
                }

                if root_opt.is_some() && !scanning_now {
                    div { class: "tl-toolbar",
                        div { class: "arc-segmented", role: "group",
                            button {
                                class: "btn btn-sm",
                                "aria-pressed": if active_subtab() == ActiveSubTab::Space { "true" } else { "false" },
                                onclick: move |_| active_subtab.set(ActiveSubTab::Space),
                                span { class: "fluent-icon", "aria-hidden": "true", "\u{EDA2} " }
                                "{txt.subtab_space}"
                            }
                            button {
                                class: "btn btn-sm",
                                "aria-pressed": if active_subtab() == ActiveSubTab::Duplicates { "true" } else { "false" },
                                onclick: move |_| active_subtab.set(ActiveSubTab::Duplicates),
                                span { class: "fluent-icon", "aria-hidden": "true", "\u{E8C8} " }
                                if has_searched_dups() {
                                    "{txt.subtab_duplicates} ({duplicate_groups.read().len()})"
                                } else {
                                    "{txt.subtab_duplicates}"
                                }
                            }
                        }
                    }
                }
            }

            if let Some(curr) = current_view_node.filter(|_| active_subtab() == ActiveSubTab::Space && !scanning_now) {
                div { class: "tl-panel",
                    div { class: "tl-toolbar wrap",
                        div { class: "row grow min-w-0",
                            if !nav_stack.read().is_empty() {
                                button {
                                    class: "btn btn-sm btn-ghost",
                                    onclick: move |_| {
                                        nav_stack.write().pop();
                                    },
                                    span { class: "fluent-icon", "aria-hidden": "true", "\u{E72B} " }
                                    "{txt.btn_up_level}"
                                }
                            }
                            span { class: "mono text-xs text-muted truncate grow", "{curr.path.display()}" }
                        }
                        div { class: "row wrap",
                            div { class: "arc-segmented", role: "group",
                                button {
                                    class: "btn btn-sm",
                                    "aria-pressed": if space_mode() == SpaceViewMode::List { "true" } else { "false" },
                                    onclick: move |_| space_mode.set(SpaceViewMode::List),
                                    "{txt.view_list}"
                                }
                                button {
                                    class: "btn btn-sm",
                                    "aria-pressed": if space_mode() == SpaceViewMode::Treemap { "true" } else { "false" },
                                    onclick: move |_| space_mode.set(SpaceViewMode::Treemap),
                                    "{txt.view_treemap}"
                                }
                            }
                            button {
                                class: "btn btn-sm btn-ghost",
                                onclick: move |_| open_folder_in_explorer(&curr.path),
                                span { class: "fluent-icon", "aria-hidden": "true", "\u{E838} " }
                                "{txt.btn_open_explorer}"
                            }
                        }
                    }

                    if !curr.children.is_empty() && space_mode() == SpaceViewMode::List {
                        div { class: "tl-toolbar",
                            span { class: "text-xs text-muted", "{txt.sort_label}" }
                            div { class: "arc-segmented", role: "group",
                                button {
                                    class: "btn btn-sm",
                                    "aria-pressed": if sort_by() == SortBy::Size { "true" } else { "false" },
                                    onclick: move |_| sort_by.set(SortBy::Size),
                                    "{txt.sort_size}"
                                }
                                button {
                                    class: "btn btn-sm",
                                    "aria-pressed": if sort_by() == SortBy::Name { "true" } else { "false" },
                                    onclick: move |_| sort_by.set(SortBy::Name),
                                    "{txt.sort_name}"
                                }
                                button {
                                    class: "btn btn-sm",
                                    "aria-pressed": if sort_by() == SortBy::Items { "true" } else { "false" },
                                    onclick: move |_| sort_by.set(SortBy::Items),
                                    "{txt.sort_items}"
                                }
                            }
                        }
                    }

                    if curr.children.is_empty() {
                        div { class: "text-xs text-muted", "{txt.empty_folder}" }
                    } else if space_mode() == SpaceViewMode::Treemap {
                        TreemapView {
                            nodes: curr.children.clone(),
                            parent_total_size: curr.total_size_bytes,
                            on_drill_down: move |node: DirNode| {
                                nav_stack.write().push(node);
                            },
                        }
                    } else {
                        div { class: "tl-rows",
                            for child in sorted_children(&curr.children, sort_by()) {
                                DirectoryRow {
                                    key: "{child.path.display()}",
                                    node: child,
                                    parent_total_size: curr.total_size_bytes,
                                    en: en,
                                    on_drill_down: move |node: DirNode| {
                                        nav_stack.write().push(node);
                                    },
                                }
                            }
                        }
                    }
                }
            } else if active_subtab() == ActiveSubTab::Duplicates && !scanning_now && root_opt.is_some() {
                div { class: "tl-panel",
                    div { class: "tl-toolbar wrap",
                        label { class: "row clickable text-xs",
                            input {
                                r#type: "checkbox",
                                checked: skip_system(),
                                disabled: hashing_now,
                                onchange: move |ev| skip_system.set(ev.checked()),
                            }
                            span { "{txt.skip_system_folders}" }
                        }
                        if hashing_now {
                            button {
                                class: "btn btn-sm btn-danger",
                                onclick: move |_| {
                                    cancel_hash_flag.store(true, Ordering::Release);
                                },
                                span { class: "fluent-icon", "aria-hidden": "true", "\u{E711} " }
                                "{txt.btn_cancel_duplicates}"
                            }
                        } else {
                            button {
                                class: "btn btn-sm btn-primary",
                                onclick: move |_| {
                                    cancel_hash_flag.store(false, Ordering::Release);
                                    trigger_duplicate_search(skip_system(), Arc::clone(&cancel_hash_flag), sig);
                                },
                                span { class: "fluent-icon", "aria-hidden": "true", "\u{E721} " }
                                "{txt.btn_find_duplicates}"
                            }
                        }
                    }

                    if hashing_now {
                        div { class: "text-xs text-muted",
                            span { class: "fluent-icon", "aria-hidden": "true", "\u{E895} " }
                            "{hash_msg}"
                        }
                    } else if !has_searched_dups() {
                        EmptyState {
                            title: txt.subtab_duplicates.to_string(),
                            description: txt.prompt_find_duplicates.to_string(),
                        }
                    } else if duplicate_groups.read().is_empty() {
                        EmptyState {
                            title: txt.subtab_duplicates.to_string(),
                            description: txt.no_duplicates_found.to_string(),
                        }
                    } else {
                        div { class: "tl-toolbar wrap",
                            div { class: "row wrap",
                                button {
                                    class: "btn btn-sm btn-ghost",
                                    onclick: move |_| {
                                        apply_selection_strategy(&mut duplicate_groups.write(), SelectionStrategy::KeepOldest);
                                    },
                                    "{txt.btn_keep_oldest}"
                                }
                                button {
                                    class: "btn btn-sm btn-ghost",
                                    onclick: move |_| {
                                        apply_selection_strategy(&mut duplicate_groups.write(), SelectionStrategy::KeepNewest);
                                    },
                                    "{txt.btn_keep_newest}"
                                }
                                button {
                                    class: "btn btn-sm btn-ghost",
                                    onclick: move |_| {
                                        apply_selection_strategy(&mut duplicate_groups.write(), SelectionStrategy::UnselectAll);
                                    },
                                    "{txt.btn_unselect_all}"
                                }
                            }
                            div { class: "row wrap",
                                span { class: "text-xs fw-semibold",
                                    "{(txt.selected_summary)(&total_selected_files, &fmt_size(total_selected_bytes))}"
                                }
                                button {
                                    class: "btn btn-sm btn-danger",
                                    disabled: total_selected_files == 0,
                                    onclick: move |_| {
                                        let mut selected_paths = Vec::new();
                                        for g in duplicate_groups.read().iter() {
                                            for f in &g.files {
                                                if f.is_selected {
                                                    selected_paths.push(f.path.clone());
                                                }
                                            }
                                        }
                                        let preview = preview_recycle(&selected_paths);
                                        pending_recycle_preview.set(Some(preview));
                                    },
                                    span { class: "fluent-icon", "aria-hidden": "true", "\u{E74D} " }
                                    "{txt.btn_recycle_selected}"
                                }
                            }
                        }

                        div { class: "stack-2",
                            for (group_idx, group) in duplicate_groups.read().clone().into_iter().enumerate() {
                                DuplicateGroupCard {
                                    key: "{group.hash_sha256}",
                                    group: group,
                                    en: en,
                                    on_toggle_file: move |file_idx: usize| {
                                        let mut groups = duplicate_groups.write();
                                        let slice: &mut [DuplicateGroup] = &mut groups;
                                        if let Some(group) = slice.get_mut(group_idx)
                                            && let Some(target_file) = group.files.get_mut(file_idx)
                                        {
                                            let target: &mut DuplicateFile = target_file;
                                            target.is_selected = !target.is_selected;
                                        }
                                    },
                                }
                            }
                        }
                    }
                }
            } else if root_opt.is_none() && !scanning_now {
                div { class: "tl-panel",
                    EmptyState {
                        title: txt.section_title.to_string(),
                        description: txt.prompt_select_scan.to_string(),
                    }
                }
            }

            if let Some((preview_to_send, confirm_desc)) = confirm_modal_info {
                ConfirmDialog {
                    title: txt.confirm_recycle_title.to_string(),
                    subtitle: None,
                    confirm_label: txt.btn_recycle_selected.to_string(),
                    cancel_label: strings(en).cancel.to_string(),
                    tone: Tone::Danger,
                    on_cancel: move |_| pending_recycle_preview.set(None),
                    on_confirm: move |_| {
                        pending_recycle_preview.set(None);
                        execute_recycle_selected(sig, preview_to_send.clone());
                    },
                    div { class: "stack-2 text-xs",
                        p { "{confirm_desc}" }
                        p { class: "text-muted", "{txt.recycle_warning}" }
                    }
                }
            }
        }
    }
}

#[component]
fn DirectoryRow(
    node: DirNode,
    parent_total_size: u64,
    en: bool,
    on_drill_down: EventHandler<DirNode>,
) -> Element {
    let txt = strings(en).analyzer;
    let size_txt = fmt_size(node.total_size_bytes);
    let items_txt = (txt.folder_items)(&node.dir_count, &node.file_count);
    let proportion_pct = if parent_total_size > 0 {
        ((node.total_size_bytes as f64 / parent_total_size as f64) * 100.0)
            .round()
            .clamp(0.0, 100.0) as u8
    } else {
        0
    };
    let open_node = node.clone();

    rsx! {
        div { class: "tl-row",
            div {
                class: "tl-row-main clickable",
                onclick: move |_| on_drill_down.call(node.clone()),
                span { class: "tl-icon fluent-icon", "aria-hidden": "true", "\u{E8B7}" }
                div { class: "grow min-w-0",
                    div { class: "tl-row-title", "{open_node.name}" }
                    div { class: "tl-row-sub", "{items_txt} • {proportion_pct}%" }
                    ProgressBar { percent: proportion_pct }
                }
            }
            div { class: "tl-status",
                span { class: "mono text-xs fw-semibold", "{size_txt}" }
                button {
                    class: "btn btn-sm btn-ghost",
                    onclick: move |_| open_folder_in_explorer(&open_node.path),
                    span { class: "fluent-icon", "aria-hidden": "true", "\u{E838}" }
                }
            }
        }
    }
}

#[component]
fn TreemapView(
    nodes: Vec<DirNode>,
    parent_total_size: u64,
    on_drill_down: EventHandler<DirNode>,
) -> Element {
    let rects = compute_treemap_rects(&nodes, parent_total_size, 1000.0, 240.0);
    rsx! {
        div { class: "stack-1",
            svg {
                view_box: "0 0 1000 240",
                width: "100%",
                height: "240",
                for item in rects {
                    g {
                        key: "{item.node.path.display()}",
                        class: "clickable",
                        onclick: move |_| on_drill_down.call(item.node.clone()),
                        title { "{item.node.name} — {fmt_size(item.node.total_size_bytes)} ({item.pct}%)" }
                        rect {
                            x: "{item.x:.1}",
                            y: "{item.y:.1}",
                            width: "{item.w:.1}",
                            height: "{item.h:.1}",
                            rx: "4",
                            fill: "var(--accent)",
                            fill_opacity: item.fill_opacity,
                            stroke: "var(--bg)",
                            stroke_width: "2",
                        }
                        if item.w >= 90.0 && item.h >= 38.0 {
                            text {
                                x: "{item.x + 8.0:.1}",
                                y: "{item.y + 20.0:.1}",
                                fill: "var(--text)",
                                font_size: "12",
                                font_weight: "600",
                                "{item.node.name} ({item.pct}%)"
                            }
                            if item.h >= 54.0 {
                                text {
                                    x: "{item.x + 8.0:.1}",
                                    y: "{item.y + 38.0:.1}",
                                    fill: "var(--text-muted)",
                                    font_size: "11",
                                    "{fmt_size(item.node.total_size_bytes)}"
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn DuplicateGroupCard(
    group: DuplicateGroup,
    en: bool,
    on_toggle_file: EventHandler<usize>,
) -> Element {
    let txt = strings(en).analyzer;
    let header_txt = (txt.group_header)(&group.files.len(), &fmt_size(group.file_size));
    let hash_short = group.hash_sha256.get(..16).unwrap_or(&group.hash_sha256);

    rsx! {
        section { class: "hw-panel stack-2",
            div { class: "row-between wrap",
                span { class: "badge", "{header_txt}" }
                span { class: "mono text-xs text-muted", "SHA-256: {hash_short}…" }
            }
            div { class: "tl-rows",
                for (file_idx, f) in group.files.into_iter().enumerate() {
                    div { key: "{f.path.display()}", class: "tl-row",
                        label { class: "tl-row-main clickable min-w-0 grow",
                            input {
                                r#type: "checkbox",
                                checked: f.is_selected,
                                onchange: move |_| on_toggle_file.call(file_idx),
                            }
                            span { class: "mono text-xs truncate grow", "{f.path.display()}" }
                        }
                        div { class: "tl-status",
                            button {
                                class: "btn btn-sm btn-ghost",
                                onclick: move |_| open_folder_in_explorer(&f.path),
                                span { class: "fluent-icon", "aria-hidden": "true", "\u{E838}" }
                            }
                        }
                    }
                }
            }
        }
    }
}
