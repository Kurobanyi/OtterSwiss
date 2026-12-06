//! Vista del monitor de procesos y conexiones de red en tiempo real.

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use dioxus::prelude::*;

use crate::core::monitor::{
    ConnectionSnapshot, NetworkProtocol, ProcessCpuCache, ProcessSnapshot, TcpState,
    collect_processes_snapshot, firewall, list_network_connections, terminate_process_safe,
};
use crate::ui::components::{ConfirmDialog, EmptyState, StatusBanner, Tone};
use crate::ui::i18n::{Lang, Msg, strings};

const MAX_HISTORY: usize = 30;

#[derive(Debug, Clone, PartialEq)]
struct MonitorSample {
    total_cpu: f32,
    total_ram_bytes: u64,
    total_disk_bytes_sec: u64,
    per_pid: HashMap<u32, (f32, u64, u64)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SortKey {
    Cpu,
    Ram,
    Disk,
    Name,
}

fn sort_processes(list: &mut [ProcessSnapshot], key: SortKey) {
    match key {
        SortKey::Cpu => list.sort_by(|a, b| b.cpu_percent.total_cmp(&a.cpu_percent)),
        SortKey::Ram => {
            list.sort_by_key(|a| std::cmp::Reverse(a.memory_working_set_bytes));
        }
        SortKey::Disk => {
            list.sort_by_key(|a| std::cmp::Reverse(a.disk_io_rate_bytes_sec));
        }
        SortKey::Name => list.sort_by_key(|p| p.name.to_ascii_lowercase()),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ActiveSubTab {
    Processes,
    Connections,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ConnectionFilter {
    All,
    Tcp,
    Udp,
    Listening,
    Established,
}

#[derive(Clone, Copy, PartialEq)]
struct MonitorViewSignals {
    is_active: Signal<bool>,
    status_msg: Signal<Option<(Msg, Tone)>>,
    processes: Signal<Vec<ProcessSnapshot>>,
    connections: Signal<Vec<ConnectionSnapshot>>,
    history: Signal<Vec<MonitorSample>>,
    pending_kill: Signal<Option<ProcessSnapshot>>,
}

fn state_label(state: Option<TcpState>) -> &'static str {
    match state {
        Some(TcpState::Listen) => "LISTEN",
        Some(TcpState::Established) => "ESTABLISHED",
        Some(TcpState::TimeWait) => "TIME_WAIT",
        Some(TcpState::CloseWait) => "CLOSE_WAIT",
        Some(TcpState::SynSent) => "SYN_SENT",
        Some(TcpState::FinWait1) => "FIN_WAIT_1",
        Some(TcpState::FinWait2) => "FIN_WAIT_2",
        _ => "OTHER",
    }
}

fn protocol_badge_class(proto: NetworkProtocol) -> &'static str {
    match proto {
        NetworkProtocol::Tcp => "badge badge-info",
        NetworkProtocol::Udp => "badge badge-neutral",
    }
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

fn trigger_monitor_loop(mut sig: MonitorViewSignals, cancel_flag: Arc<AtomicBool>) {
    spawn(async move {
        while *sig.is_active.read() {
            if cancel_flag.load(Ordering::Relaxed) {
                break;
            }

            let procs = tokio::task::spawn_blocking(move || {
                let mut cpu_cache = ProcessCpuCache::default();
                let mut name_map = HashMap::new();
                let list = collect_processes_snapshot(&mut cpu_cache);
                name_map.clear();
                for p in &list {
                    name_map.insert(p.pid, p.name.clone());
                }
                let conns = list_network_connections(&name_map);
                (list, conns)
            })
            .await;

            if let Ok((procs, conns)) = procs {
                let mut total_cpu = 0.0f32;
                let mut total_ram_bytes = 0u64;
                let mut total_disk = 0u64;
                let mut per_pid = HashMap::with_capacity(procs.len());
                for p in &procs {
                    total_cpu += p.cpu_percent;
                    total_ram_bytes = total_ram_bytes.saturating_add(p.memory_working_set_bytes);
                    total_disk = total_disk.saturating_add(p.disk_io_rate_bytes_sec);
                    per_pid.insert(
                        p.pid,
                        (
                            p.cpu_percent,
                            p.memory_working_set_bytes,
                            p.disk_io_rate_bytes_sec,
                        ),
                    );
                }
                let sample = MonitorSample {
                    total_cpu: total_cpu.clamp(0.0, 100.0),
                    total_ram_bytes,
                    total_disk_bytes_sec: total_disk,
                    per_pid,
                };
                sig.history.with_mut(|hist| {
                    hist.push(sample);
                    if hist.len() > MAX_HISTORY {
                        let excess = hist.len() - MAX_HISTORY;
                        hist.drain(0..excess);
                    }
                });
                sig.processes.set(procs);
                sig.connections.set(conns);
            }

            tokio::time::sleep(std::time::Duration::from_secs(2)).await;
        }
    });
}

fn execute_kill_process(mut sig: MonitorViewSignals, proc: ProcessSnapshot) {
    spawn(async move {
        let pid = proc.pid;
        let name = proc.name.clone();
        let name_for_msg = proc.name.clone();
        let res = tokio::task::spawn_blocking(move || terminate_process_safe(pid, &name)).await;

        match res {
            Ok(Ok(())) => {
                sig.status_msg.set(Some((
                    Msg::new(move |en| (strings(en).monitor.process_killed)(&name_for_msg, &pid)),
                    Tone::Success,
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
    });
}

#[component]
pub fn MonitorView() -> Element {
    let lang = use_context::<Signal<Lang>>();
    let l = lang();
    let en = l.is_en();
    let txt = strings(en).monitor;

    let mut active_subtab = use_signal(|| ActiveSubTab::Processes);
    let mut conn_filter = use_signal(|| ConnectionFilter::All);
    let mut search_query = use_signal(String::new);
    let mut sort_key = use_signal(|| SortKey::Cpu);

    let is_active = use_signal(|| true);
    let status_msg = use_signal(|| None::<(Msg, Tone)>);
    let processes = use_signal(Vec::<ProcessSnapshot>::new);
    let connections = use_signal(Vec::<ConnectionSnapshot>::new);
    let history = use_signal(Vec::<MonitorSample>::new);
    let mut selected_pid = use_signal(|| None::<u32>);
    let mut pending_kill = use_signal(|| None::<ProcessSnapshot>);

    let cancel_flag = use_hook(|| Arc::new(AtomicBool::new(false)));

    let sig = MonitorViewSignals {
        is_active,
        status_msg,
        processes,
        connections,
        history,
        pending_kill,
    };

    use_hook(move || {
        trigger_monitor_loop(sig, Arc::clone(&cancel_flag));
    });

    let q = search_query().trim().to_ascii_lowercase();
    let procs_list = processes();
    let conns_list = connections();
    let hist_list = history();
    let cur_selected_pid = selected_pid();
    let selected_proc = cur_selected_pid
        .and_then(|pid| procs_list.iter().find(|p| p.pid == pid))
        .cloned();

    let mut filtered_procs: Vec<ProcessSnapshot> = procs_list
        .into_iter()
        .filter(|p| {
            if q.is_empty() {
                return true;
            }
            p.name.to_ascii_lowercase().contains(&q)
                || p.pid.to_string().contains(&q)
                || p.exe_path
                    .as_ref()
                    .is_some_and(|ex| ex.to_string_lossy().to_ascii_lowercase().contains(&q))
        })
        .collect();
    sort_processes(&mut filtered_procs, sort_key());

    let filtered_conns: Vec<ConnectionSnapshot> = conns_list
        .into_iter()
        .filter(|c| {
            let proto_ok = match conn_filter() {
                ConnectionFilter::All => true,
                ConnectionFilter::Tcp => c.protocol == NetworkProtocol::Tcp,
                ConnectionFilter::Udp => c.protocol == NetworkProtocol::Udp,
                ConnectionFilter::Listening => c.state == Some(TcpState::Listen),
                ConnectionFilter::Established => c.state == Some(TcpState::Established),
            };
            if !proto_ok {
                return false;
            }
            if q.is_empty() {
                return true;
            }
            let proc_name = c.process_name.as_deref().unwrap_or("");
            proc_name.to_ascii_lowercase().contains(&q)
                || c.pid.to_string().contains(&q)
                || c.local_addr.to_string().contains(&q)
                || c.remote_addr.is_some_and(|r| r.to_string().contains(&q))
        })
        .collect();

    let kill_modal_element = match pending_kill() {
        Some(p) => {
            let title = (txt.confirm_kill_title)(&p.name, &p.pid);
            let proc_for_confirm = p.clone();
            let path_desc = p
                .exe_path
                .as_ref()
                .map(|path| path.to_string_lossy().to_string())
                .unwrap_or(p.name);
            rsx! {
                ConfirmDialog {
                    title: title,
                    subtitle: None,
                    confirm_label: txt.action_kill.to_string(),
                    cancel_label: strings(en).cancel.to_string(),
                    tone: Tone::Danger,
                    on_cancel: move |_| pending_kill.set(None),
                    on_confirm: move |_| {
                        pending_kill.set(None);
                        execute_kill_process(sig, proc_for_confirm.clone());
                    },
                    div { class: "stack-2 text-xs",
                        p { "{txt.confirm_kill_desc}" }
                        p { class: "mono text-muted", "{path_desc}" }
                    }
                }
            }
        }
        None => rsx! {},
    };

    rsx! {
        div { class: "content-body",
            if let Some((msg, tone)) = status_msg() {
                StatusBanner {
                    tone: tone,
                    text: msg.text(en),
                }
            }

            if active_subtab() == ActiveSubTab::Processes {
                MonitorCharts {
                    history: hist_list,
                    selected_proc: selected_proc.clone(),
                    txt: txt,
                    on_clear_selection: move |_| selected_pid.set(None),
                }
                if let Some(p) = selected_proc {
                    FirewallBar { key: "{p.pid}", proc: p, txt: txt }
                }
            }

            div { class: "tl-panel",
                div { class: "tl-toolbar wrap",
                    div { class: "arc-segmented", role: "group",
                        button {
                            class: "btn btn-sm",
                            "aria-pressed": if active_subtab() == ActiveSubTab::Processes { "true" } else { "false" },
                            onclick: move |_| active_subtab.set(ActiveSubTab::Processes),
                            span { class: "fluent-icon", "aria-hidden": "true", "\u{E9D9} " }
                            "{txt.subtab_processes} ({filtered_procs.len()})"
                        }
                        button {
                            class: "btn btn-sm",
                            "aria-pressed": if active_subtab() == ActiveSubTab::Connections { "true" } else { "false" },
                            onclick: move |_| active_subtab.set(ActiveSubTab::Connections),
                            span { class: "fluent-icon", "aria-hidden": "true", "\u{E774} " }
                            "{txt.subtab_connections} ({filtered_conns.len()})"
                        }
                    }
                    input {
                        class: "input grow-wide",
                        r#type: "text",
                        placeholder: txt.search_placeholder,
                        "aria-label": txt.search_placeholder,
                        value: "{search_query()}",
                        oninput: move |ev| search_query.set(ev.value()),
                    }
                }

                if active_subtab() == ActiveSubTab::Processes {
                    div { class: "tl-toolbar wrap",
                        span { class: "text-xs text-muted", "{txt.sort_by}" }
                        div { class: "arc-segmented", role: "group", "aria-label": "{txt.sort_by}",
                            for (key, label) in [
                                (SortKey::Cpu, txt.th_cpu),
                                (SortKey::Ram, txt.th_ram),
                                (SortKey::Disk, txt.th_disk),
                                (SortKey::Name, txt.th_name),
                            ] {
                                button {
                                    key: "{label}",
                                    class: "btn btn-sm",
                                    "aria-pressed": if sort_key() == key { "true" } else { "false" },
                                    onclick: move |_| sort_key.set(key),
                                    "{label}"
                                }
                            }
                        }
                    }
                }

                if active_subtab() == ActiveSubTab::Connections {
                    div { class: "tl-toolbar",
                        div { class: "arc-segmented", role: "group",
                            button {
                                class: "btn btn-sm",
                                "aria-pressed": if conn_filter() == ConnectionFilter::All { "true" } else { "false" },
                                onclick: move |_| conn_filter.set(ConnectionFilter::All),
                                "{txt.filter_all}"
                            }
                            button {
                                class: "btn btn-sm",
                                "aria-pressed": if conn_filter() == ConnectionFilter::Tcp { "true" } else { "false" },
                                onclick: move |_| conn_filter.set(ConnectionFilter::Tcp),
                                "{txt.filter_tcp}"
                            }
                            button {
                                class: "btn btn-sm",
                                "aria-pressed": if conn_filter() == ConnectionFilter::Udp { "true" } else { "false" },
                                onclick: move |_| conn_filter.set(ConnectionFilter::Udp),
                                "{txt.filter_udp}"
                            }
                            button {
                                class: "btn btn-sm",
                                "aria-pressed": if conn_filter() == ConnectionFilter::Listening { "true" } else { "false" },
                                onclick: move |_| conn_filter.set(ConnectionFilter::Listening),
                                "{txt.filter_listening}"
                            }
                            button {
                                class: "btn btn-sm",
                                "aria-pressed": if conn_filter() == ConnectionFilter::Established { "true" } else { "false" },
                                onclick: move |_| conn_filter.set(ConnectionFilter::Established),
                                "{txt.filter_established}"
                            }
                        }
                    }
                }
            }

            if active_subtab() == ActiveSubTab::Processes {
                if filtered_procs.is_empty() {
                    div { class: "tl-panel mt-2",
                        EmptyState {
                            title: txt.subtab_processes.to_string(),
                            description: txt.empty_processes.to_string(),
                        }
                    }
                } else {
                    div { class: "tl-panel mt-2",
                        table { class: "table-data",
                            thead {
                                tr {
                                    th { "{txt.th_pid}" }
                                    th { "{txt.th_name}" }
                                    th { "{txt.th_cpu}" }
                                    th { "{txt.th_ram}" }
                                    th { "{txt.th_disk}" }
                                    th { "" }
                                }
                            }
                            tbody {
                                for p in filtered_procs {
                                    ProcessTableRow {
                                        key: "{p.pid}",
                                        is_selected: cur_selected_pid == Some(p.pid),
                                        proc: p,
                                        txt: txt,
                                        on_select: move |pid: u32| {
                                            if selected_pid() == Some(pid) {
                                                selected_pid.set(None);
                                            } else {
                                                selected_pid.set(Some(pid));
                                            }
                                        },
                                        on_kill: move |target: ProcessSnapshot| {
                                            pending_kill.set(Some(target));
                                        },
                                    }
                                }
                            }
                        }
                    }
                }
            } else if active_subtab() == ActiveSubTab::Connections {
                if filtered_conns.is_empty() {
                    div { class: "tl-panel mt-2",
                        EmptyState {
                            title: txt.subtab_connections.to_string(),
                            description: txt.empty_connections.to_string(),
                        }
                    }
                } else {
                    div { class: "tl-panel mt-2",
                        table { class: "table-data",
                            thead {
                                tr {
                                    th { "{txt.th_proto}" }
                                    th { "{txt.th_local}" }
                                    th { "{txt.th_remote}" }
                                    th { "{txt.th_state}" }
                                    th { "{txt.th_owner}" }
                                }
                            }
                            tbody {
                                for (idx, c) in filtered_conns.into_iter().enumerate() {
                                    ConnectionTableRow {
                                        key: "{connection_row_key(idx, &c)}",
                                        conn: c,
                                        txt: txt,
                                    }
                                }
                            }
                        }
                    }
                }
            }

            {kill_modal_element}
        }
    }
}

fn build_series_points(
    values: &[f32],
    max_val: f32,
    width: f32,
    height: f32,
) -> (String, String, Option<(f32, f32)>) {
    if values.is_empty() {
        return (String::new(), String::new(), None);
    }
    let denom = max_val.max(1.0);
    let pad_y = 6.0;
    let usable_h = (height - pad_y * 2.0).max(1.0);
    let count = values.len();
    let mut line_pts = Vec::with_capacity(count);
    let mut last_xy = None;

    for (idx, &v) in values.iter().enumerate() {
        let x = if count == 1 {
            width
        } else {
            (idx as f32 / (count - 1) as f32) * width
        };
        let norm = (v / denom).clamp(0.0, 1.0);
        let y = (height - pad_y) - norm * usable_h;
        line_pts.push(format!("{x:.1},{y:.1}"));
        last_xy = Some((x, y));
    }

    let first_x = 0.0f32;
    let last_x = last_xy.map_or(width, |(x, _)| x);
    let line_str = line_pts.join(" ");
    let area_str = format!("{first_x:.1},{height:.1} {line_str} {last_x:.1},{height:.1}");
    (line_str, area_str, last_xy)
}

#[component]
fn FirewallBar(
    proc: ProcessSnapshot,
    txt: &'static crate::ui::i18n::monitor::MonitorStrings,
) -> Element {
    let en = use_context::<Signal<Lang>>().read().is_en();
    let mut blocked = use_signal(|| false);
    let mut busy = use_signal(|| false);
    let mut status = use_signal(|| Option::<(Msg, Tone)>::None);

    let exe = proc.exe_path.clone();
    let exe_for_probe = exe.clone();
    use_future(move || {
        let exe = exe_for_probe.clone();
        async move {
            if let Some(path) = exe
                && let Ok(state) =
                    tokio::task::spawn_blocking(move || firewall::is_blocked(&path)).await
            {
                blocked.set(state);
            }
        }
    });

    let Some(exe_path) = exe else {
        return rsx! { p { class: "text-xs text-muted", "{txt.fw_no_path}" } };
    };

    let pid = proc.pid;
    let name = proc.name.clone();
    let can_block = !proc.is_critical;
    let toggle = move |_| {
        let target_blocked = !*blocked.read();
        let path = exe_path.clone();
        let name = name.clone();
        busy.set(true);
        status.set(None);
        spawn(async move {
            let res = tokio::task::spawn_blocking(move || {
                if target_blocked {
                    firewall::block_executable(pid, &name, &path)
                } else {
                    firewall::unblock_executable(&path)
                }
            })
            .await;
            match res {
                Ok(Ok(())) => {
                    blocked.set(target_blocked);
                    status.set(Some((
                        Msg::new(move |en| {
                            let t = &strings(en).monitor;
                            if target_blocked {
                                t.fw_blocked_ok
                            } else {
                                t.fw_unblocked_ok
                            }
                            .to_string()
                        }),
                        Tone::Success,
                    )));
                }
                Ok(Err(e)) => status.set(Some((Msg::from(e), Tone::Danger))),
                Err(e) => status.set(Some((Msg::plain(e.to_string()), Tone::Danger))),
            }
            busy.set(false);
        });
    };

    rsx! {
        div { class: "mon-proc-pill",
            div { class: "row",
                if *blocked.read() {
                    span { class: "badge badge-warning", "{txt.fw_blocked_badge}" }
                }
                span { class: "mono text-xs text-muted", "{exe_path_display(&proc)}" }
            }
            button {
                class: if *blocked.read() { "btn btn-sm" } else { "btn btn-sm btn-danger" },
                disabled: *busy.read() || !can_block,
                onclick: toggle,
                if *blocked.read() { "{txt.fw_unblock}" } else { "{txt.fw_block}" }
            }
        }
        if let Some((msg, tone)) = status.read().clone() {
            StatusBanner { tone: tone, text: msg.text(en) }
        }
    }
}

fn exe_path_display(proc: &ProcessSnapshot) -> String {
    proc.exe_path
        .as_ref()
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_default()
}

#[component]
fn MonitorCharts(
    history: Vec<MonitorSample>,
    selected_proc: Option<ProcessSnapshot>,
    txt: &'static crate::ui::i18n::monitor::MonitorStrings,
    on_clear_selection: EventHandler<()>,
) -> Element {
    const W: f32 = 320.0;
    const H: f32 = 96.0;

    let cpu_totals: Vec<f32> = history.iter().map(|s| s.total_cpu).collect();
    let ram_totals_mb: Vec<f32> = history
        .iter()
        .map(|s| s.total_ram_bytes as f32 / (1024.0 * 1024.0))
        .collect();
    let max_ram_mb = ram_totals_mb
        .iter()
        .copied()
        .fold(1024.0f32, f32::max)
        .max(1.0);

    let (cpu_line, cpu_area, cpu_last) = build_series_points(&cpu_totals, 100.0, W, H);
    let (ram_line, ram_area, ram_last) = build_series_points(&ram_totals_mb, max_ram_mb, W, H);

    let disk_totals_mb: Vec<f32> = history
        .iter()
        .map(|s| s.total_disk_bytes_sec as f32 / (1024.0 * 1024.0))
        .collect();
    let max_disk_mb = disk_totals_mb.iter().copied().fold(1.0f32, f32::max);
    let (disk_line, disk_area, disk_last) = build_series_points(&disk_totals_mb, max_disk_mb, W, H);
    let cur_disk_txt = format!(
        "{}/s",
        fmt_size(history.last().map_or(0, |s| s.total_disk_bytes_sec))
    );

    let sel_pid = selected_proc.as_ref().map(|p| p.pid);
    let sel_cpu_vals: Vec<f32> = sel_pid
        .map(|pid| {
            history
                .iter()
                .map(|s| {
                    s.per_pid
                        .get(&pid)
                        .map_or(0.0, |(c, _, _)| c.clamp(0.0, 100.0))
                })
                .collect()
        })
        .unwrap_or_default();
    let sel_ram_vals: Vec<f32> = sel_pid
        .map(|pid| {
            history
                .iter()
                .map(|s| {
                    s.per_pid
                        .get(&pid)
                        .map_or(0.0, |(_, r, _)| *r as f32 / (1024.0 * 1024.0))
                })
                .collect()
        })
        .unwrap_or_default();

    let (sel_cpu_line, sel_cpu_area, sel_cpu_last) =
        build_series_points(&sel_cpu_vals, 100.0, W, H);
    let (sel_ram_line, sel_ram_area, sel_ram_last) =
        build_series_points(&sel_ram_vals, max_ram_mb, W, H);
    let sel_disk_vals: Vec<f32> = sel_pid
        .map(|pid| {
            history
                .iter()
                .map(|s| {
                    s.per_pid
                        .get(&pid)
                        .map_or(0.0, |(_, _, d)| *d as f32 / (1024.0 * 1024.0))
                })
                .collect()
        })
        .unwrap_or_default();
    let (sel_disk_line, sel_disk_area, sel_disk_last) =
        build_series_points(&sel_disk_vals, max_disk_mb, W, H);

    let cur_total_cpu = history.last().map_or(0.0, |s| s.total_cpu);
    let cur_total_ram = history.last().map_or(0, |s| s.total_ram_bytes);
    let cur_total_ram_txt = fmt_size(cur_total_ram);

    let (proc_cpu_pct, proc_ram_bytes, proc_cpu_share_w, proc_ram_share_w) =
        if let Some(ref p) = selected_proc {
            let cpu_w = (p.cpu_percent.clamp(0.0, 100.0) / 100.0) * 100.0;
            let ram_ratio = if cur_total_ram > 0 {
                (p.memory_working_set_bytes as f32 / cur_total_ram as f32).clamp(0.0, 1.0)
            } else {
                0.0
            };
            (
                p.cpu_percent,
                p.memory_working_set_bytes,
                cpu_w,
                ram_ratio * 100.0,
            )
        } else {
            (0.0, 0, 0.0, 0.0)
        };
    let total_cpu_bar_w = cur_total_cpu.clamp(0.0, 100.0);

    rsx! {
        div { class: "mon-charts-wrap",
            div { class: "mon-charts-grid",
                // Gráfica de CPU %
                div { class: "mon-chart-card",
                    div { class: "mon-chart-head",
                        span { class: "fw-semibold", "{txt.chart_cpu_title}" }
                        span { class: "mono fw-semibold", "{cur_total_cpu:.1}%" }
                    }
                    svg {
                        class: "mon-chart-svg",
                        view_box: "0 0 320 96",
                        preserve_aspect_ratio: "none",
                        line { class: "mon-grid-line", x1: "0", y1: "24", x2: "320", y2: "24" }
                        line { class: "mon-grid-line", x1: "0", y1: "48", x2: "320", y2: "48" }
                        line { class: "mon-grid-line", x1: "0", y1: "72", x2: "320", y2: "72" }
                        if !cpu_area.is_empty() {
                            polygon { class: "mon-area-total", points: "{cpu_area}" }
                            polyline { class: "mon-line-total", points: "{cpu_line}" }
                        }
                        if !sel_cpu_area.is_empty() {
                            polygon { class: "mon-area-proc", points: "{sel_cpu_area}" }
                            polyline { class: "mon-line-proc", points: "{sel_cpu_line}" }
                        }
                        if let Some((lx, ly)) = cpu_last {
                            circle { class: "mon-dot-total", cx: "{lx:.1}", cy: "{ly:.1}", r: "3.2" }
                        }
                        if let Some((sx, sy)) = sel_cpu_last {
                            circle { class: "mon-dot-proc", cx: "{sx:.1}", cy: "{sy:.1}", r: "3.8" }
                        }
                    }
                    svg { class: "mon-share-svg", view_box: "0 0 100 10", preserve_aspect_ratio: "none",
                        rect { class: "mon-share-total", x: "0", y: "0", width: "{total_cpu_bar_w:.1}", height: "10" }
                        if selected_proc.is_some() {
                            rect { class: "mon-share-proc", x: "0", y: "0", width: "{proc_cpu_share_w:.1}", height: "10" }
                        }
                    }
                    div { class: "mon-legend-row",
                        span {
                            span { class: "mon-dot-swatch" }
                            "{txt.chart_total_label}: {cur_total_cpu:.1}%"
                        }
                        if let Some(ref p) = selected_proc {
                            span {
                                span { class: "mon-dot-swatch mon-dot-swatch-proc" }
                                "{p.name}: {proc_cpu_pct:.1}%"
                            }
                        }
                    }
                }

                // Gráfica de RAM
                div { class: "mon-chart-card",
                    div { class: "mon-chart-head",
                        span { class: "fw-semibold", "{txt.chart_ram_title}" }
                        span { class: "mono fw-semibold", "{cur_total_ram_txt}" }
                    }
                    svg {
                        class: "mon-chart-svg",
                        view_box: "0 0 320 96",
                        preserve_aspect_ratio: "none",
                        line { class: "mon-grid-line", x1: "0", y1: "24", x2: "320", y2: "24" }
                        line { class: "mon-grid-line", x1: "0", y1: "48", x2: "320", y2: "48" }
                        line { class: "mon-grid-line", x1: "0", y1: "72", x2: "320", y2: "72" }
                        if !ram_area.is_empty() {
                            polygon { class: "mon-area-total", points: "{ram_area}" }
                            polyline { class: "mon-line-total", points: "{ram_line}" }
                        }
                        if !sel_ram_area.is_empty() {
                            polygon { class: "mon-area-proc", points: "{sel_ram_area}" }
                            polyline { class: "mon-line-proc", points: "{sel_ram_line}" }
                        }
                        if let Some((lx, ly)) = ram_last {
                            circle { class: "mon-dot-total", cx: "{lx:.1}", cy: "{ly:.1}", r: "3.2" }
                        }
                        if let Some((sx, sy)) = sel_ram_last {
                            circle { class: "mon-dot-proc", cx: "{sx:.1}", cy: "{sy:.1}", r: "3.8" }
                        }
                    }
                    svg { class: "mon-share-svg", view_box: "0 0 100 10", preserve_aspect_ratio: "none",
                        rect { class: "mon-share-total", x: "0", y: "0", width: "100", height: "10" }
                        if selected_proc.is_some() {
                            rect { class: "mon-share-proc", x: "0", y: "0", width: "{proc_ram_share_w:.1}", height: "10" }
                        }
                    }
                    div { class: "mon-legend-row",
                        span {
                            span { class: "mon-dot-swatch" }
                            "{txt.chart_total_label}: {cur_total_ram_txt}"
                        }
                        if let Some(ref p) = selected_proc {
                            span {
                                span { class: "mon-dot-swatch mon-dot-swatch-proc" }
                                "{p.name}: {fmt_size(proc_ram_bytes)} ({proc_ram_share_w:.1}%)"
                            }
                        }
                    }
                }

                // Gráfica de disco (E/S)
                div { class: "mon-chart-card",
                    div { class: "mon-chart-head",
                        span { class: "fw-semibold", "{txt.chart_disk_title}" }
                        span { class: "mono fw-semibold", "{cur_disk_txt}" }
                    }
                    svg {
                        class: "mon-chart-svg",
                        view_box: "0 0 320 96",
                        preserve_aspect_ratio: "none",
                        line { class: "mon-grid-line", x1: "0", y1: "24", x2: "320", y2: "24" }
                        line { class: "mon-grid-line", x1: "0", y1: "48", x2: "320", y2: "48" }
                        line { class: "mon-grid-line", x1: "0", y1: "72", x2: "320", y2: "72" }
                        if !disk_area.is_empty() {
                            polygon { class: "mon-area-total", points: "{disk_area}" }
                            polyline { class: "mon-line-total", points: "{disk_line}" }
                        }
                        if !sel_disk_area.is_empty() {
                            polygon { class: "mon-area-proc", points: "{sel_disk_area}" }
                            polyline { class: "mon-line-proc", points: "{sel_disk_line}" }
                        }
                        if let Some((lx, ly)) = disk_last {
                            circle { class: "mon-dot-total", cx: "{lx:.1}", cy: "{ly:.1}", r: "3.2" }
                        }
                        if let Some((sx, sy)) = sel_disk_last {
                            circle { class: "mon-dot-proc", cx: "{sx:.1}", cy: "{sy:.1}", r: "3.8" }
                        }
                    }
                    div { class: "mon-legend-row",
                        span {
                            span { class: "mon-dot-swatch" }
                            "{txt.chart_total_label}: {cur_disk_txt}"
                        }
                        if let Some(ref p) = selected_proc {
                            span {
                                span { class: "mon-dot-swatch mon-dot-swatch-proc" }
                                "{p.name}: {fmt_size(p.disk_io_rate_bytes_sec)}/s"
                            }
                        }
                    }
                }
            }

            if let Some(ref p) = selected_proc {
                div { class: "mon-proc-pill",
                    div { class: "row",
                        span { class: "mon-dot-swatch mon-dot-swatch-proc" }
                        span { class: "fw-semibold", "{txt.chart_selected_label}: {p.name} (PID {p.pid})" }
                        span { class: "mono text-xs text-muted",
                            "CPU {p.cpu_percent:.1}% · RAM {fmt_size(p.memory_working_set_bytes)} ({proc_ram_share_w:.1}%)"
                        }
                    }
                    button {
                        class: "btn btn-sm",
                        onclick: move |_| on_clear_selection.call(()),
                        "{txt.chart_clear_selection}"
                    }
                }
            } else {
                p { class: "text-xs text-muted", "{txt.chart_hint_select}" }
            }
        }
    }
}

#[component]
fn ProcessTableRow(
    is_selected: bool,
    proc: ProcessSnapshot,
    txt: &'static crate::ui::i18n::monitor::MonitorStrings,
    on_select: EventHandler<u32>,
    on_kill: EventHandler<ProcessSnapshot>,
) -> Element {
    let cpu_str = format!("{:.1}%", proc.cpu_percent);
    let ram_str = fmt_size(proc.memory_working_set_bytes);
    let disk_str = format!("{}/s", fmt_size(proc.disk_io_rate_bytes_sec));
    let pid = proc.pid;

    rsx! {
        tr {
            class: "mon-row-selectable",
            "data-selected": if is_selected { "true" } else { "false" },
            onclick: move |_| on_select.call(pid),
            td { class: "mono", "{proc.pid}" }
            td {
                div { class: "row",
                    span { class: "fw-semibold", "{proc.name}" }
                    if proc.is_critical {
                        span { class: "badge badge-neutral", "{txt.protected_badge}" }
                    }
                }
            }
            td { class: "mono", "{cpu_str}" }
            td { class: "mono", "{ram_str}" }
            td { class: "mono text-xs text-muted", "{disk_str}" }
            td { class: "text-right",
                button {
                    class: "btn btn-sm btn-danger",
                    disabled: proc.is_critical,
                    onclick: move |ev| {
                        ev.stop_propagation();
                        on_kill.call(proc.clone());
                    },
                    "{txt.action_kill}"
                }
            }
        }
    }
}

fn connection_row_key(idx: usize, conn: &ConnectionSnapshot) -> String {
    format!("{idx}-{:?}-{}-{}", conn.protocol, conn.local_addr, conn.pid)
}

#[component]
fn ConnectionTableRow(
    conn: ConnectionSnapshot,
    txt: &'static crate::ui::i18n::monitor::MonitorStrings,
) -> Element {
    let proto_cls = protocol_badge_class(conn.protocol);
    let proto_name = match conn.protocol {
        NetworkProtocol::Tcp => "TCP",
        NetworkProtocol::Udp => "UDP",
    };
    let remote_txt = conn
        .remote_addr
        .map(|r| r.to_string())
        .unwrap_or_else(|| "—".to_string());
    let state_txt = state_label(conn.state);
    let owner_txt = match conn.process_name {
        Some(ref name) => format!("{} (PID {})", name, conn.pid),
        None => format!("PID {}", conn.pid),
    };

    rsx! {
        tr {
            td { span { class: "{proto_cls}", "{proto_name}" } }
            td { class: "mono text-xs", "{conn.local_addr}" }
            td { class: "mono text-xs text-muted", "{remote_txt}" }
            td { class: "mono text-xs", "{state_txt}" }
            td { class: "text-xs", "{owner_txt}" }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::{IpAddr, Ipv4Addr, SocketAddr};

    /// Regresión (`UI-27`): múltiples conexiones con el mismo `(protocol, local_addr, pid)` deben producir claves únicas.
    #[test]
    fn connection_row_key_es_unico_con_duplicados() {
        let local = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 49664);
        let c1 = ConnectionSnapshot {
            protocol: NetworkProtocol::Tcp,
            local_addr: local,
            remote_addr: Some(SocketAddr::new(IpAddr::V4(Ipv4Addr::new(1, 1, 1, 1)), 443)),
            state: Some(TcpState::Established),
            pid: 1800,
            process_name: Some("lsass.exe".to_string()),
        };
        let c2 = ConnectionSnapshot {
            remote_addr: Some(SocketAddr::new(IpAddr::V4(Ipv4Addr::new(8, 8, 8, 8)), 443)),
            ..c1.clone()
        };
        assert_ne!(connection_row_key(0, &c1), connection_row_key(1, &c2));
    }
}
