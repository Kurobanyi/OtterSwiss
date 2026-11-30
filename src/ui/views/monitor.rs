//! Vista del monitor de procesos y conexiones de red en tiempo real.

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use dioxus::prelude::*;

use crate::core::monitor::{
    ConnectionSnapshot, NetworkProtocol, ProcessCpuCache, ProcessSnapshot, TcpState,
    collect_processes_snapshot, list_network_connections, terminate_process_safe,
};
use crate::ui::components::{ConfirmDialog, EmptyState, StatusBanner, Tone};
use crate::ui::i18n::{Lang, Msg, strings};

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

    let is_active = use_signal(|| true);
    let status_msg = use_signal(|| None::<(Msg, Tone)>);
    let processes = use_signal(Vec::<ProcessSnapshot>::new);
    let connections = use_signal(Vec::<ConnectionSnapshot>::new);
    let mut pending_kill = use_signal(|| None::<ProcessSnapshot>);

    let cancel_flag = use_hook(|| Arc::new(AtomicBool::new(false)));

    let sig = MonitorViewSignals {
        is_active,
        status_msg,
        processes,
        connections,
        pending_kill,
    };

    use_hook(move || {
        trigger_monitor_loop(sig, Arc::clone(&cancel_flag));
    });

    let q = search_query().trim().to_ascii_lowercase();
    let procs_list = processes();
    let conns_list = connections();

    let filtered_procs: Vec<ProcessSnapshot> = procs_list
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
                                        proc: p,
                                        txt: txt,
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
                                for c in filtered_conns {
                                    ConnectionTableRow {
                                        key: "{c.protocol:?}-{c.local_addr}-{c.pid}",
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

#[component]
fn ProcessTableRow(
    proc: ProcessSnapshot,
    txt: &'static crate::ui::i18n::monitor::MonitorStrings,
    on_kill: EventHandler<ProcessSnapshot>,
) -> Element {
    let cpu_str = format!("{:.1}%", proc.cpu_percent);
    let ram_str = fmt_size(proc.memory_working_set_bytes);
    let disk_str = format!("{}/s", fmt_size(proc.disk_io_rate_bytes_sec));

    rsx! {
        tr {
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
                    onclick: move |_| on_kill.call(proc.clone()),
                    "{txt.action_kill}"
                }
            }
        }
    }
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
