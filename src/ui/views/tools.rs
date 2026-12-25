use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use dioxus::prelude::*;

use crate::core::cleaner;
use crate::core::context_menu;
use crate::core::diagnostics::{self, BootCrashDiagnostics};
use crate::core::error::CoreError;
use crate::core::hash::{self, FileHashResult, HashCompareOutcome};
use crate::core::optimize::power_plan::{self, PowerPlanChoice};
use crate::core::platform::elevation;
use crate::core::repair::{self, RepairAction, RepairReport};
use crate::core::store::app_store::{self, AppCategory, CuratedPackage, InstallSource};
use crate::core::store::dependencies;
use crate::core::sys_tools::{self, SuiteApp};
use crate::core::system_report;
use crate::ui::components::{
    ConfirmDialog, EmptyState, ProgressBar, StatusBanner, StoreAppIcon, Tone,
};
use crate::ui::format::bytes_mb;
use crate::ui::i18n::core_text::tr;
use crate::ui::i18n::{Lang, Msg, pick, strings};
use crate::ui::installer::{
    InstallJobRequest, InstallStatus, InstallerDispatcher, ToolsSharedState,
};

fn push_session_log(mut log: Signal<Vec<(Msg, Tone)>>, msg: Msg, tone: Tone) {
    let mut entries = log.write();
    entries.insert(0, (msg, tone));
    entries.truncate(6);
}

/// Instala o quita el menú contextual; sin permisos, relanza la app como administrador y espera el cambio.
async fn toggle_context_menu(
    currently_active: bool,
    mut active: Signal<bool>,
    mut tools_state: Signal<ToolsSharedState>,
    session_log: Signal<Vec<(Msg, Tone)>>,
) {
    let res = tokio::task::spawn_blocking(move || {
        if currently_active {
            context_menu::uninstall()
        } else {
            context_menu::install()
        }
    })
    .await
    .unwrap_or_else(|e| {
        Err(CoreError::SystemTool {
            message: e.to_string(),
            source: Some(Box::new(e)),
        })
    });

    match res {
        Ok(()) => {
            let next = !currently_active;
            *active.write() = next;
            let msg = Msg::new(move |is_en| {
                let t = strings(is_en).tools;
                if next {
                    t.quick_ctx_installed.to_string()
                } else {
                    t.quick_ctx_removed.to_string()
                }
            });
            tools_state.write().tool_log = Some((msg.clone(), Tone::Success));
            push_session_log(session_log, msg, Tone::Success);
        }
        Err(CoreError::NotElevated(_)) => {
            let flag = if currently_active {
                crate::core::cli::UNINSTALL_CONTEXT_MENU
            } else {
                crate::core::cli::INSTALL_CONTEXT_MENU
            };
            if elevation::relaunch_as_admin(&[flag]).is_ok() {
                for _ in 0..8 {
                    tokio::time::sleep(Duration::from_millis(250)).await;
                    let installed_now = context_menu::is_installed().unwrap_or(currently_active);
                    if installed_now != currently_active {
                        *active.write() = installed_now;
                        let msg = Msg::new(move |is_en| {
                            let t = strings(is_en).tools;
                            if installed_now {
                                t.quick_ctx_installed.to_string()
                            } else {
                                t.quick_ctx_removed.to_string()
                            }
                        });
                        push_session_log(session_log, msg, Tone::Success);
                        break;
                    }
                }
            }
        }
        Err(e) => {
            let msg = Msg::from(e);
            tools_state.write().tool_log = Some((msg.clone(), Tone::Danger));
            push_session_log(session_log, msg, Tone::Danger);
        }
    }
}

/// Paquetes del catálogo que se ven con la búsqueda `query` (en minúsculas) y la categoría `cat`.
fn filter_catalog(query: &str, cat: Option<AppCategory>) -> Vec<&'static CuratedPackage> {
    app_store::get_catalog()
        .iter()
        .filter(|p| cat.is_none_or(|c| p.category == c))
        .filter(|p| {
            query.is_empty()
                || p.name.to_ascii_lowercase().contains(query)
                || p.copyright_holder.to_ascii_lowercase().contains(query)
                || p.description_es.to_ascii_lowercase().contains(query)
                || p.description_en.to_ascii_lowercase().contains(query)
        })
        .collect()
}

#[component]
pub fn ToolsView() -> Element {
    let en = use_context::<Signal<Lang>>().read().is_en();
    let tools_state = use_context::<Signal<ToolsSharedState>>();
    let local_working = use_signal(|| false);
    let session_log = use_signal(Vec::<(Msg, Tone)>::new);
    let power_current = use_signal(power_plan::current_power_plan);
    let power_backup = use_signal(power_plan::has_quick_power_backup);
    let ctx_active = use_signal(|| context_menu::is_installed().unwrap_or(false));

    let state = tools_state.read();
    let any_busy = state.is_working || *local_working.read();

    rsx! {
        div { class: "content-body",
            if state.is_working {
                InstallProgressCard {}
            }
            if let Some((msg, tone)) = state.tool_log.clone() {
                StatusBanner { tone, text: msg.text(en) }
            }
            QuickProfilesCard {
                any_busy,
                local_working,
                session_log,
                power_current,
                power_backup,
                ctx_active,
            }
            RepairCard { any_busy, local_working }
            DiagnosticsReportCard { any_busy }
            HashCheckerCard {}
            ContextMenuCard { any_busy, local_working, ctx_active, session_log }
            PowerPlanCard { any_busy, current: power_current, has_backup: power_backup, session_log }
            Viewer3DCard {}
            OtterSuiteCard {}
            BatchAppStoreCard {}
            RuntimesCard { any_busy }
        }
    }
}

#[component]
fn QuickProfilesCard(
    any_busy: bool,
    mut local_working: Signal<bool>,
    session_log: Signal<Vec<(Msg, Tone)>>,
    mut power_current: Signal<Option<PowerPlanChoice>>,
    mut power_backup: Signal<bool>,
    ctx_active: Signal<bool>,
) -> Element {
    let en = use_context::<Signal<Lang>>().read().is_en();
    let txt = strings(en).tools;
    let tools_state = use_context::<Signal<ToolsSharedState>>();
    let mut confirm_remove_ctx = use_signal(|| false);

    let run_quick_clean = move |_| {
        local_working.set(true);
        spawn(async move {
            let res = tokio::task::spawn_blocking(|| {
                let cancel = AtomicBool::new(false);
                let items = cleaner::run_full_cleanup(24, false, &cancel);
                let bytes: u64 = items.iter().map(|r| r.bytes_freed).sum();
                let files: usize = items.iter().map(|r| r.files_removed).sum();
                (files, bytes)
            })
            .await;
            match res {
                Ok((files, bytes)) => {
                    let size = bytes_mb(bytes);
                    push_session_log(
                        session_log,
                        Msg::new(move |is_en| {
                            (strings(is_en).tools.quick_clean_done)(files, &size)
                        }),
                        Tone::Success,
                    );
                }
                Err(e) => push_session_log(session_log, Msg::plain(e.to_string()), Tone::Danger),
            }
            local_working.set(false);
        });
    };

    let mut apply_plan = move |choice: PowerPlanChoice| {
        local_working.set(true);
        spawn(async move {
            let res =
                tokio::task::spawn_blocking(move || power_plan::apply_quick_power_plan(choice))
                    .await;
            match res {
                Ok(Ok(())) => push_session_log(
                    session_log,
                    Msg::new(|is_en| strings(is_en).tools.power_applied.to_string()),
                    Tone::Success,
                ),
                Ok(Err(e)) => push_session_log(session_log, Msg::from(e), Tone::Danger),
                Err(e) => push_session_log(session_log, Msg::plain(e.to_string()), Tone::Danger),
            }
            power_current.set(power_plan::current_power_plan());
            power_backup.set(power_plan::has_quick_power_backup());
            local_working.set(false);
        });
    };

    let revert_power = move |_| {
        local_working.set(true);
        spawn(async move {
            let res = tokio::task::spawn_blocking(power_plan::restore_quick_power_plan).await;
            match res {
                Ok(Ok(())) => push_session_log(
                    session_log,
                    Msg::new(|is_en| strings(is_en).tools.power_restored.to_string()),
                    Tone::Success,
                ),
                Ok(Err(e)) => push_session_log(session_log, Msg::from(e), Tone::Danger),
                Err(e) => push_session_log(session_log, Msg::plain(e.to_string()), Tone::Danger),
            }
            power_current.set(power_plan::current_power_plan());
            power_backup.set(power_plan::has_quick_power_backup());
            local_working.set(false);
        });
    };

    let run_quick_report = move |_| {
        local_working.set(true);
        spawn(async move {
            let res = tokio::task::spawn_blocking(|| -> Result<bool, CoreError> {
                let Some(path) = rfd::FileDialog::new()
                    .set_file_name("otterswiss-report.json")
                    .add_filter("JSON", &["json"])
                    .save_file()
                else {
                    return Ok(false);
                };
                let report = system_report::build_system_report();
                system_report::export_report_json(&report, &path)?;
                Ok(true)
            })
            .await;
            match res {
                Ok(Ok(true)) => push_session_log(
                    session_log,
                    Msg::new(|is_en| strings(is_en).tools.diag_saved.to_string()),
                    Tone::Success,
                ),
                Ok(Ok(false)) => {}
                Ok(Err(e)) => push_session_log(session_log, Msg::from(e), Tone::Danger),
                Err(e) => push_session_log(session_log, Msg::plain(e.to_string()), Tone::Danger),
            }
            local_working.set(false);
        });
    };

    let mut remove_ctx = move || {
        local_working.set(true);
        spawn(async move {
            toggle_context_menu(true, ctx_active, tools_state, session_log).await;
            local_working.set(false);
        });
    };

    let history = session_log.read().clone();
    let can_revert_power = *power_backup.read();
    let can_remove_ctx = *ctx_active.read();

    rsx! {
        if *confirm_remove_ctx.read() {
            ConfirmDialog {
                title: txt.confirm_remove_menu_title.to_string(),
                subtitle: Some(txt.confirm_remove_menu_desc.to_string()),
                confirm_label: strings(en).uninstall.to_string(),
                cancel_label: strings(en).cancel.to_string(),
                tone: Tone::Danger,
                on_cancel: move |_| confirm_remove_ctx.set(false),
                on_confirm: move |_| {
                    confirm_remove_ctx.set(false);
                    remove_ctx();
                },
            }
        }
        ToolsGroup {
            title: txt.quick_title.to_string(),
            note: Some(txt.quick_desc.to_string()),
            div { class: "tl-panel stack-2",
                div { class: "tl-toolbar wrap",
                    button {
                        class: "btn btn-sm btn-primary",
                        disabled: any_busy,
                        onclick: run_quick_clean,
                        "{txt.quick_clean_temp}"
                    }
                    button {
                        class: "btn btn-sm",
                        disabled: any_busy,
                        onclick: move |_| apply_plan(PowerPlanChoice::Balanced),
                        "{txt.quick_balanced}"
                    }
                    button {
                        class: "btn btn-sm",
                        disabled: any_busy,
                        onclick: move |_| apply_plan(PowerPlanChoice::UltimatePerformance),
                        "{txt.quick_ultimate}"
                    }
                    button {
                        class: "btn btn-sm",
                        disabled: any_busy,
                        onclick: run_quick_report,
                        "{txt.quick_report_json}"
                    }
                }
                div { class: "row wrap gap-2",
                    button {
                        class: "btn btn-sm",
                        disabled: any_busy || !can_revert_power,
                        onclick: revert_power,
                        "{txt.quick_undo_power}"
                    }
                    if can_remove_ctx {
                        button {
                            class: "btn btn-sm btn-danger",
                            disabled: any_busy,
                            onclick: move |_| confirm_remove_ctx.set(true),
                            "{txt.quick_undo_ctx_menu}"
                        }
                    }
                }
                div { class: "stack-1",
                    div { class: "text-xs fw-semibold", "{txt.quick_history_title}" }
                    if history.is_empty() {
                        div { class: "text-xs text-muted", "{txt.quick_history_empty}" }
                    } else {
                        for (idx, (msg, tone)) in history.into_iter().enumerate() {
                            StatusBanner { key: "qlog-{idx}", tone, text: msg.text(en) }
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn Viewer3DCard() -> Element {
    let en = use_context::<Signal<Lang>>().read().is_en();
    let txt = strings(en).tools;
    let launch = move |_| {
        if let Ok(exe) = std::env::current_exe() {
            let _ = std::process::Command::new(exe)
                .arg(crate::core::cli::VIEWER_3D)
                .spawn();
        }
    };

    rsx! {
        ToolsGroup { title: txt.viewer3d_title.to_string(), note: Some(txt.viewer3d_desc.to_string()),
            div { class: "tl-panel",
                div { class: "tl-row",
                    div { class: "tl-row-main",
                        span { class: "tl-icon fluent-icon", "aria-hidden": "true", "\u{F158}" }
                        div { class: "grow text-xs text-muted", "{txt.viewer3d_empty}" }
                    }
                    div { class: "tl-status",
                        button { class: "btn btn-sm btn-primary", onclick: launch, "{txt.viewer3d_open}" }
                    }
                }
            }
        }
    }
}

#[component]
fn OtterSuiteCard() -> Element {
    let en = use_context::<Signal<Lang>>().read().is_en();
    let txt = strings(en).tools;
    let html_installed = use_hook(|| sys_tools::detect_suite_app(SuiteApp::OtterHtml).is_some());
    let office_installed =
        use_hook(|| sys_tools::detect_suite_app(SuiteApp::OtterOffice).is_some());
    let mut launch_error = use_signal(|| Option::<Msg>::None);

    let apps = [
        (
            SuiteApp::OtterHtml,
            "\u{E943}",
            txt.suite_html_desc,
            html_installed,
        ),
        (
            SuiteApp::OtterOffice,
            "\u{E8A5}",
            txt.suite_office_desc,
            office_installed,
        ),
    ];

    rsx! {
        ToolsGroup {
            title: txt.suite_title.to_string(),
            note: Some(txt.suite_desc.to_string()),
            div { class: "tl-panel",
                for (app, icon, desc, installed) in apps {
                    div { key: "{app.name()}", class: "tl-row",
                        div { class: "tl-row-main",
                            span { class: "tl-icon fluent-icon", "aria-hidden": "true", "{icon}" }
                            div { class: "stack-1 grow",
                                div { class: "fw-semibold", "{app.name()}" }
                                div { class: "text-xs text-muted", "{desc}" }
                            }
                        }
                        div { class: "tl-status",
                            span {
                                class: if installed { "badge badge-success" } else { "badge badge-warning" },
                                span { class: "fluent-icon", "aria-hidden": "true",
                                    if installed {
                                        "\u{E73E}"
                                    } else {
                                        "\u{E896}"
                                    }
                                }
                                if installed {
                                    "{txt.suite_installed}"
                                } else {
                                    "{txt.suite_not_installed}"
                                }
                            }
                            button {
                                class: if installed { "btn btn-sm btn-primary" } else { "btn btn-sm" },
                                onclick: move |_| {
                                    launch_error.set(None);
                                    if let Err(e) = sys_tools::open_or_download_suite_app(app) {
                                        launch_error.set(Some(Msg::from(e)));
                                    }
                                },
                                if installed {
                                    "{txt.suite_open}"
                                } else {
                                    "{txt.suite_download}"
                                }
                            }
                        }
                    }
                }
                div { class: "tl-row",
                    div { class: "tl-row-main",
                        span { class: "tl-icon fluent-icon", "aria-hidden": "true", "\u{E774}" }
                        div { class: "stack-1 grow",
                            div { class: "fw-semibold", "OtterSolutions" }
                            div { class: "text-xs text-muted", "{txt.suite_portal_desc}" }
                        }
                    }
                    div { class: "tl-status",
                        span { class: "badge badge-info",
                            span { class: "fluent-icon", "aria-hidden": "true", "\u{E774}" }
                            "{txt.suite_portal_badge}"
                        }
                        button {
                            class: "btn btn-sm",
                            onclick: move |_| sys_tools::open_external_url(sys_tools::OTTER_SOLUTIONS_URL),
                            "{txt.suite_visit}"
                        }
                    }
                }
            }
            if let Some(err) = launch_error.read().clone() {
                StatusBanner { tone: Tone::Danger, text: err.text(en) }
            }
        }
    }
}

#[component]
fn PowerPlanCard(
    any_busy: bool,
    mut current: Signal<Option<PowerPlanChoice>>,
    mut has_backup: Signal<bool>,
    session_log: Signal<Vec<(Msg, Tone)>>,
) -> Element {
    let en = use_context::<Signal<Lang>>().read().is_en();
    let txt = strings(en).tools;
    let mut busy = use_signal(|| false);
    let mut status = use_signal(|| Option::<(Msg, Tone)>::None);

    let mut apply = move |choice: PowerPlanChoice| {
        busy.set(true);
        status.set(None);
        spawn(async move {
            let res =
                tokio::task::spawn_blocking(move || power_plan::apply_quick_power_plan(choice))
                    .await;
            match res {
                Ok(Ok(())) => {
                    let msg = Msg::new(|is_en| strings(is_en).tools.power_applied.to_string());
                    status.set(Some((msg.clone(), Tone::Success)));
                    push_session_log(session_log, msg, Tone::Success);
                }
                Ok(Err(e)) => {
                    let msg = Msg::from(e);
                    status.set(Some((msg.clone(), Tone::Danger)));
                    push_session_log(session_log, msg, Tone::Danger);
                }
                Err(e) => {
                    let msg = Msg::plain(e.to_string());
                    status.set(Some((msg.clone(), Tone::Danger)));
                    push_session_log(session_log, msg, Tone::Danger);
                }
            }
            current.set(power_plan::current_power_plan());
            has_backup.set(power_plan::has_quick_power_backup());
            busy.set(false);
        });
    };
    let restore = move |_| {
        busy.set(true);
        status.set(None);
        spawn(async move {
            let res = tokio::task::spawn_blocking(power_plan::restore_quick_power_plan).await;
            match res {
                Ok(Ok(())) => {
                    let msg = Msg::new(|is_en| strings(is_en).tools.power_restored.to_string());
                    status.set(Some((msg.clone(), Tone::Success)));
                    push_session_log(session_log, msg, Tone::Success);
                }
                Ok(Err(e)) => {
                    let msg = Msg::from(e);
                    status.set(Some((msg.clone(), Tone::Danger)));
                    push_session_log(session_log, msg, Tone::Danger);
                }
                Err(e) => {
                    let msg = Msg::plain(e.to_string());
                    status.set(Some((msg.clone(), Tone::Danger)));
                    push_session_log(session_log, msg, Tone::Danger);
                }
            }
            current.set(power_plan::current_power_plan());
            has_backup.set(power_plan::has_quick_power_backup());
            busy.set(false);
        });
    };

    let disabled = any_busy || *busy.read();
    let plans = [
        (PowerPlanChoice::Balanced, txt.power_balanced),
        (PowerPlanChoice::HighPerformance, txt.power_high),
        (PowerPlanChoice::UltimatePerformance, txt.power_ultimate),
    ];

    rsx! {
        ToolsGroup { title: txt.power_title.to_string(), note: Some(txt.power_desc.to_string()),
            div { class: "tl-panel",
                div { class: "tl-row",
                    div { class: "tl-row-main",
                        span { class: "tl-icon fluent-icon", "aria-hidden": "true", "\u{E945}" }
                        div { class: "arc-segmented", role: "group", "aria-label": "{txt.power_title}",
                            for (choice, label) in plans {
                                button {
                                    key: "{label}",
                                    class: "btn btn-sm",
                                    disabled: disabled,
                                    "aria-pressed": if *current.read() == Some(choice) { "true" } else { "false" },
                                    onclick: move |_| apply(choice),
                                    "{label}"
                                }
                            }
                        }
                    }
                    div { class: "tl-status",
                        button {
                            class: "btn btn-sm",
                            disabled: disabled || !*has_backup.read(),
                            onclick: restore,
                            "{txt.power_restore}"
                        }
                    }
                }
            }
            if let Some((msg, tone)) = status.read().clone() {
                StatusBanner { text: msg.text(en), tone: tone }
            }
        }
    }
}

/// Grupo de la página: título de sección, nota opcional y su contenido.
#[component]
fn ToolsGroup(title: String, note: Option<String>, children: Element) -> Element {
    rsx! {
        div { class: "stack-2",
            div { class: "stack-1",
                div { class: "section-title", "{title}" }
                if let Some(note) = note {
                    div { class: "text-xs text-muted", "{note}" }
                }
            }
            {children}
        }
    }
}

/// Aviso fijo mientras hay una instalación en curso, con su barra de progreso.
#[component]
fn InstallProgressCard() -> Element {
    let en = use_context::<Signal<Lang>>().read().is_en();
    let txt = strings(en).tools;
    let tools_state = use_context::<Signal<ToolsSharedState>>();
    let state = tools_state.read();
    rsx! {
        div { class: "info-bar info-bar-warning", role: "status",
            span { class: "info-bar-icon fluent-icon", "aria-hidden": "true", "\u{E896}" }
            div { class: "tl-progress",
                div { class: "info-bar-text",
                    strong { class: "info-bar-title", "{strings(en).installing}" }
                    span { class: "info-bar-message", "{txt.installing_please_keep_otterswiss_open}" }
                }
                if let Some(lbl) = state.progress_label.as_ref() {
                    div { class: "text-xs text-muted", "{lbl} ({state.progress_percent}%)" }
                }
                ProgressBar { percent: state.progress_percent }
            }
        }
    }
}

fn trigger_repair(
    mut working: Signal<bool>,
    mut running_action: Signal<Option<RepairAction>>,
    mut repair_report: Signal<Option<RepairReport>>,
    mut repair_error: Signal<Option<Msg>>,
    action: RepairAction,
) {
    working.set(true);
    running_action.set(Some(action));
    repair_report.set(None);
    repair_error.set(None);
    spawn(async move {
        let res = tokio::task::spawn_blocking(move || repair::run_repair_action(action))
            .await
            .unwrap_or_else(|e| {
                Err(CoreError::SystemTool {
                    message: e.to_string(),
                    source: Some(Box::new(e)),
                })
            });
        match res {
            Ok(report) => repair_report.set(Some(report)),
            Err(e) => repair_error.set(Some(Msg::from(e))),
        }
        running_action.set(None);
        working.set(false);
    });
}

#[component]
fn RepairCard(any_busy: bool, local_working: Signal<bool>) -> Element {
    let en = use_context::<Signal<Lang>>().read().is_en();
    let txt = strings(en).tools;
    let working = local_working;
    let running_action = use_signal(|| None::<RepairAction>);
    let repair_report = use_signal(|| None::<RepairReport>);
    let repair_error = use_signal(|| None::<Msg>);

    let buttons = [
        (RepairAction::RestorePoint, txt.action_restore_point),
        (RepairAction::DismCheck, txt.action_dism_check),
        (RepairAction::DismRestore, txt.action_dism_restore),
        (RepairAction::SfcScan, txt.action_sfc),
        (RepairAction::NetworkReset, txt.action_net_reset),
        (RepairAction::PowerRequests, txt.action_power_requests),
    ];

    let report_data = repair_report.read().clone();
    let err_msg = repair_error.read().clone();

    rsx! {
        ToolsGroup {
            title: txt.repair_title.to_string(),
            note: Some(txt.repair_note.to_string()),
            div { class: "tl-panel stack-2",
                div { class: "tl-toolbar wrap",
                    for (act, label) in buttons {
                        button {
                            key: "{label}",
                            class: "btn btn-sm",
                            disabled: any_busy,
                            onclick: move |_| trigger_repair(working, running_action, repair_report, repair_error, act),
                            "{label}"
                        }
                    }
                }

                if running_action.read().is_some() {
                    StatusBanner { tone: Tone::Info, text: txt.repair_running.to_string() }
                }
                if let Some(err) = err_msg {
                    StatusBanner { tone: Tone::Danger, text: err.text(en) }
                }
                if let Some(rep) = report_data {
                    StatusBanner {
                        tone: if rep.success { Tone::Success } else { Tone::Warning },
                        text: if rep.success {
                            txt.repair_done_ok.to_string()
                        } else {
                            txt.repair_done_warn.to_string()
                        },
                    }
                    if !rep.output.is_empty() {
                        div { class: "modal-list mono pre-wrap", "{rep.output}" }
                    }
                }
            }
        }
    }
}

#[component]
fn ContextMenuCard(
    any_busy: bool,
    local_working: Signal<bool>,
    ctx_active: Signal<bool>,
    session_log: Signal<Vec<(Msg, Tone)>>,
) -> Element {
    let en = use_context::<Signal<Lang>>().read().is_en();
    let txt = strings(en).tools;
    let tools_state = use_context::<Signal<ToolsSharedState>>();
    let active = ctx_active;
    let mut working = local_working;

    // UI-24: quitar el menú se confirma; instalarlo no.
    let mut confirm_remove = use_signal(|| false);
    let mut run_toggle = move || {
        let currently_active = *active.read();
        working.set(true);
        spawn(async move {
            toggle_context_menu(currently_active, active, tools_state, session_log).await;
            working.set(false);
        });
    };
    let on_toggle = move |_| {
        if *active.read() {
            confirm_remove.set(true);
        } else {
            run_toggle();
        }
    };

    rsx! {
        if *confirm_remove.read() {
            ConfirmDialog {
                title: txt.confirm_remove_menu_title.to_string(),
                subtitle: Some(txt.confirm_remove_menu_desc.to_string()),
                confirm_label: strings(en).uninstall.to_string(),
                cancel_label: strings(en).cancel.to_string(),
                tone: Tone::Danger,
                on_cancel: move |_| confirm_remove.set(false),
                on_confirm: move |_| {
                    confirm_remove.set(false);
                    run_toggle();
                },
            }
        }
        ToolsGroup { title: txt.explorer_context_menu.to_string(), note: None,
            div { class: "tl-panel",
                div { class: "tl-row",
                    div { class: "tl-row-main",
                        span { class: "tl-icon fluent-icon", "aria-hidden": "true", "\u{E8B7}" }
                        div { class: "grow", "{txt.right_click_compress_zip_extract}" }
                    }
                    div { class: "tl-status",
                        span {
                            class: if *active.read() { "badge badge-success" } else { "badge badge-warning" },
                            span { class: "fluent-icon", "aria-hidden": "true",
                                if *active.read() {
                                    "\u{E73E}"
                                } else { "\u{E7BA}" }
                            }
                            if *active.read() {
                                "{strings(en).installed_runtime}"
                            } else { "{txt.not_installed}" }
                        }
                        button {
                            class: if *active.read() { "btn btn-sm btn-danger" } else { "btn btn-sm" },
                            disabled: any_busy,
                            onclick: on_toggle,
                            if *active.read() {
                                "{strings(en).uninstall}"
                            } else { "{txt.install}" }
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn RuntimesCard(any_busy: bool) -> Element {
    let en = use_context::<Signal<Lang>>().read().is_en();
    let txt = strings(en).tools;
    let tools_state = use_context::<Signal<ToolsSharedState>>();
    let dispatcher = use_context::<InstallerDispatcher>();
    let state = tools_state.read();

    rsx! {
        ToolsGroup {
            title: txt.gaming_runtimes.to_string(),
            note: Some(txt.essential_official_windows_libraries.to_string()),
            div { class: "tl-panel",
                for dep in dependencies::get_catalog() {
                    {
                        let installed = state.dep_states.get(dep.id).copied().unwrap_or(false);
                        let dep_id = dep.id;
                        let tx = dispatcher.tx.clone();
                        rsx! {
                            div { key: "{dep_id}", class: "tl-row",
                                div { class: "tl-row-main",
                                    span { class: "tl-icon fluent-icon", "aria-hidden": "true", "\u{E7B8}" }
                                    div { class: "grow", "{dep.name}" }
                                }
                                div { class: "tl-status",
                                    span {
                                        class: if installed { "badge badge-success" } else { "badge badge-warning" },
                                        span { class: "fluent-icon", "aria-hidden": "true",
                                            if installed {
                                                "\u{E73E}"
                                            } else { "\u{E7BA}" }
                                        }
                                        if installed {
                                            "{strings(en).installed_runtime}"
                                        } else { "{txt.missing}" }
                                    }
                                    if !installed {
                                        button {
                                            class: "btn btn-sm",
                                            disabled: any_busy,
                                            onclick: move |_| {
                                                let _ = tx.send(InstallJobRequest::InstallRuntime(dep_id));
                                            },
                                            "{txt.install}"
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// Búsqueda y filtro por categoría de la tienda (dos filas de la barra de herramientas del panel).
#[component]
fn StoreFilters(
    search_query: Signal<String>,
    selected_cat: Signal<Option<AppCategory>>,
) -> Element {
    let en = use_context::<Signal<Lang>>().read().is_en();
    let txt = strings(en).tools;
    let mut search_query = search_query;
    let mut selected_cat = selected_cat;
    let cur_cat = *selected_cat.read();
    let categories = [
        AppCategory::Gaming,
        AppCategory::Communication,
        AppCategory::Utilities,
        AppCategory::Browsers,
        AppCategory::Development,
        AppCategory::UwpRestoration,
    ];

    rsx! {
        div { class: "tl-toolbar",
            input {
                r#type: "text",
                class: "input grow-wide",
                placeholder: "{strings(en).store_search}",
                "aria-label": "{strings(en).store_search}",
                value: "{search_query.read()}",
                oninput: move |evt| search_query.set(evt.value()),
            }
        }
        div { class: "tl-toolbar",
            // TE-28: la categoría elegida se marca con aria-pressed, no alternando btn-primary.
            div {
                class: "arc-segmented",
                role: "group",
                "aria-label": "{txt.categories_label}",
                button {
                    class: "btn btn-sm",
                    "aria-pressed": if cur_cat.is_none() { "true" } else { "false" },
                    onclick: move |_| selected_cat.set(None),
                    "{strings(en).all_categories}"
                }
                for cat in categories {
                    {
                        let cat_label = tr(cat.label(), en);
                        let is_selected_cat = cur_cat == Some(cat);
                        rsx! {
                            button {
                                key: "{cat_label}",
                                class: "btn btn-sm",
                                "aria-pressed": if is_selected_cat { "true" } else { "false" },
                                onclick: move |_| selected_cat.set(Some(cat)),
                                "{cat_label}"
                            }
                        }
                    }
                }
            }
        }
    }
}

/// Instalar lo marcado, cancelar o limpiar la selección, y el resumen del último lote.
#[component]
fn StoreActions(
    selected: Signal<HashSet<&'static str>>,
    search_query: Signal<String>,
    selected_cat: Signal<Option<AppCategory>>,
    selected_count: usize,
) -> Element {
    let en = use_context::<Signal<Lang>>().read().is_en();
    let tools_state = use_context::<Signal<ToolsSharedState>>();
    let dispatcher = use_context::<InstallerDispatcher>();
    let mut selected = selected;
    let state = tools_state.read();
    let is_running = state.is_working;

    let on_install_selected = {
        let tx = dispatcher.tx.clone();
        move |_| {
            // UI-21: solo lo que se ve; lo marcado y oculto por el filtro no se instala a ciegas.
            let q = search_query.read().trim().to_ascii_lowercase();
            let ids: Vec<&'static str> = filter_catalog(&q, *selected_cat.read())
                .into_iter()
                .filter(|p| selected.read().contains(p.id))
                .map(|p| p.id)
                .collect();

            if !ids.is_empty() && tx.send(InstallJobRequest::InstallAppBatch(ids)).is_ok() {
                selected.write().clear();
            }
        }
    };

    rsx! {
        div { class: "tl-toolbar tl-actions",
            button {
                class: "btn btn-primary",
                disabled: is_running || selected_count == 0,
                onclick: on_install_selected,
                span { class: "fluent-icon", "aria-hidden": "true", "\u{E896}" }
                if is_running {
                    "{strings(en).installing}"
                } else { "{(strings(en).tools.install_selected)(&selected_count)}" }
            }
            if is_running {
                button {
                    class: "btn btn-danger",
                    onclick: move |_| dispatcher.cancel_flag.store(true, Ordering::Release),
                    "{strings(en).cancel}"
                }
            } else if selected_count > 0 {
                button {
                    class: "btn",
                    onclick: move |_| selected.write().clear(),
                    "{strings(en).clear}"
                }
            }

            if let Some(msg) = state.summary_msg.as_ref().map(|m| m.text(en)) {
                span { class: "badge badge-info tl-summary", "{msg}" }
            }
        }
    }
}

/// Una app del catálogo: casilla, datos y estado de instalación.
#[component]
fn StoreRow(pkg: &'static CuratedPackage, selected: Signal<HashSet<&'static str>>) -> Element {
    let en = use_context::<Signal<Lang>>().read().is_en();
    let txt = strings(en).tools;
    let tools_state = use_context::<Signal<ToolsSharedState>>();
    let state = tools_state.read();
    let mut selected = selected;

    let pkg_id = pkg.id;
    let is_checked = selected.read().contains(pkg_id);
    let is_installed = state.installed_app_ids.contains(pkg_id);
    let st = state.app_statuses.get(pkg_id).cloned();
    let desc = pick(en, pkg.description_es, pkg.description_en);
    let cat_tag = tr(pkg.category.label(), en);
    let version_label = match pkg.source {
        InstallSource::Store { .. } => "Microsoft Store".to_string(),
        InstallSource::Winget { .. } => strings(en).latest_version.to_string(),
    };

    rsx! {
        div { class: "tl-row",
            label { class: "tl-row-main clickable",
                input {
                    r#type: "checkbox",
                    checked: is_checked,
                    disabled: state.is_working,
                    onchange: move |evt| {
                        let mut set = selected.write();
                        if evt.checked() {
                            set.insert(pkg_id);
                        } else {
                            set.remove(pkg_id);
                        }
                    },
                }
                StoreAppIcon { id: pkg.id, icon: pkg.icon }
                div { class: "grow",
                    div { class: "fw-semibold", "{tr(pkg.name, en)}" }
                    div { class: "text-xs text-muted", "{desc}" }
                    div { class: "text-xs text-muted",
                        "{cat_tag} · {version_label} · © {pkg.copyright_holder}"
                    }
                    if let Some(InstallStatus::Failed(err_msg)) = st.as_ref() {
                        // TE-27 (regresión de UI-18): texto en `--danger-text`, que cumple AA; `--danger` es para fondos.
                        div { class: "text-xs text-danger", "{err_msg.text(en)}" }
                    }
                }
            }

            div { class: "tl-status",
                if is_installed {
                    span { class: "badge badge-success",
                        span { class: "fluent-icon", "aria-hidden": "true", "\u{E73E}" }
                        "{strings(en).installed_app}"
                    }
                }
                if let Some(ref status) = st {
                    match status {
                        InstallStatus::Queued => rsx! { span { class: "badge badge-info", "{strings(en).queued}" } },
                        InstallStatus::Installing => rsx! { span { class: "badge badge-warning", "{strings(en).installing}" } },
                        InstallStatus::Done => rsx! { span { class: "badge badge-success", "{strings(en).done}" } },
                        InstallStatus::Failed(_) => rsx! { span { class: "badge badge-danger", "{txt.failed}" } },
                    }
                }
            }
        }
    }
}

#[component]
pub fn BatchAppStoreCard() -> Element {
    let en = use_context::<Signal<Lang>>().read().is_en();
    let selected = use_signal(HashSet::<&'static str>::new);
    let search_query = use_signal(String::new);
    let selected_cat = use_signal(|| Option::<AppCategory>::None);

    let q = search_query.read().trim().to_ascii_lowercase();
    let filtered_catalog = filter_catalog(&q, *selected_cat.read());
    let selected_count = filtered_catalog
        .iter()
        .filter(|p| selected.read().contains(p.id))
        .count();

    rsx! {
        ToolsGroup {
            title: strings(en).store_title.to_string(),
            note: Some(strings(en).store_subtitle.to_string()),
            div { class: "tl-panel",
                StoreFilters { search_query, selected_cat }
                StoreActions { selected, search_query, selected_cat, selected_count }

                if filtered_catalog.is_empty() {
                    EmptyState {
                        title: strings(en).store_empty.to_string(),
                        description: strings(en).store_empty_hint.to_string(),
                    }
                } else {
                    div { class: "tl-rows",
                        for pkg in filtered_catalog {
                            StoreRow { key: "{pkg.id}", pkg, selected }
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn DiagnosticsReportCard(any_busy: bool) -> Element {
    let en = use_context::<Signal<Lang>>().read().is_en();
    let txt = strings(en).tools;
    let mut diag_busy = use_signal(|| false);
    let mut diag_result = use_signal(|| Option::<BootCrashDiagnostics>::None);
    let mut diag_msg = use_signal(|| Option::<(Msg, Tone)>::None);
    let has_battery = use_hook(diagnostics::has_system_battery);

    let run_scan = move |_| {
        diag_busy.set(true);
        diag_msg.set(None);
        spawn(async move {
            let res =
                tokio::task::spawn_blocking(diagnostics::run_boot_and_crash_diagnostics).await;
            match res {
                Ok(Ok(d)) => diag_result.set(Some(d)),
                Ok(Err(e)) => diag_msg.set(Some((Msg::from(e), Tone::Danger))),
                Err(e) => diag_msg.set(Some((Msg::plain(e.to_string()), Tone::Danger))),
            }
            diag_busy.set(false);
        });
    };

    let export_report = move |as_html: bool| {
        let mut diag_busy = diag_busy;
        let mut diag_msg = diag_msg;
        diag_busy.set(true);
        diag_msg.set(None);
        spawn(async move {
            let ext = if as_html { "html" } else { "json" };
            let default_name = format!("otterswiss-report.{ext}");
            let res = tokio::task::spawn_blocking(move || -> Result<bool, CoreError> {
                let Some(path) = rfd::FileDialog::new()
                    .set_file_name(&default_name)
                    .add_filter(ext.to_uppercase(), &[ext])
                    .save_file()
                else {
                    return Ok(false);
                };
                let report = system_report::build_system_report();
                if as_html {
                    system_report::export_report_html(&report, &path)?;
                } else {
                    system_report::export_report_json(&report, &path)?;
                }
                Ok(true)
            })
            .await;
            match res {
                Ok(Ok(true)) => diag_msg.set(Some((
                    Msg::new(move |is_en| strings(is_en).tools.diag_saved.to_string()),
                    Tone::Success,
                ))),
                Ok(Ok(false)) => {}
                Ok(Err(e)) => diag_msg.set(Some((Msg::from(e), Tone::Danger))),
                Err(e) => diag_msg.set(Some((Msg::plain(e.to_string()), Tone::Danger))),
            }
            diag_busy.set(false);
        });
    };

    let export_battery = move |_| {
        diag_busy.set(true);
        diag_msg.set(None);
        spawn(async move {
            let res = tokio::task::spawn_blocking(|| -> Result<bool, CoreError> {
                let Some(path) = rfd::FileDialog::new()
                    .set_file_name("battery-report.html")
                    .add_filter("HTML", &["html"])
                    .save_file()
                else {
                    return Ok(false);
                };
                diagnostics::generate_battery_report(&path)?;
                Ok(true)
            })
            .await;
            match res {
                Ok(Ok(true)) => diag_msg.set(Some((
                    Msg::new(move |is_en| strings(is_en).tools.diag_saved.to_string()),
                    Tone::Success,
                ))),
                Ok(Ok(false)) => {}
                Ok(Err(e)) => diag_msg.set(Some((Msg::from(e), Tone::Danger))),
                Err(e) => diag_msg.set(Some((Msg::plain(e.to_string()), Tone::Danger))),
            }
            diag_busy.set(false);
        });
    };

    let disabled = any_busy || *diag_busy.read();
    let diag_snap = diag_result.read().clone();

    rsx! {
        ToolsGroup {
            title: txt.diag_title.to_string(),
            note: Some(txt.diag_note.to_string()),
            div { class: "tl-panel stack-2",
                div { class: "row wrap gap-2",
                    button { class: "btn btn-primary btn-sm", disabled, onclick: run_scan, "{txt.diag_run}" }
                    button { class: "btn btn-sm", disabled, onclick: move |_| export_report(false), "{txt.diag_export_json}" }
                    button { class: "btn btn-sm", disabled, onclick: move |_| export_report(true), "{txt.diag_export_html}" }
                    if has_battery {
                        button { class: "btn btn-sm", disabled, onclick: export_battery, "{txt.diag_battery_report}" }
                    }
                }
                if let Some((msg, tone)) = diag_msg.read().clone() {
                    StatusBanner { text: msg.text(en), tone }
                }
                if let Some(d) = diag_snap {
                    div { class: "stack-1",
                        div { class: "item-row row-between",
                            span { "{txt.diag_boot_label}" }
                            span { class: "fw-semibold",
                                {d.last_boot_ms.map_or_else(|| txt.diag_not_available.to_string(), |ms| format!("{ms} ms"))}
                            }
                        }
                        div { class: "item-row row-between",
                            span { "{txt.diag_kp41_label}" }
                            span { class: "badge badge-info", "{d.kernel_power_count}" }
                        }
                        div { class: "item-row row-between",
                            span { "{txt.diag_bugcheck_label}" }
                            span { class: "badge badge-info", "{d.bugcheck_count}" }
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn HashCheckerCard() -> Element {
    let en = use_context::<Signal<Lang>>().read().is_en();
    let txt = strings(en).tools;
    let mut busy = use_signal(|| false);
    let mut result = use_signal(|| Option::<FileHashResult>::None);
    let mut err_msg = use_signal(|| Option::<Msg>::None);
    let mut expected = use_signal(String::new);

    let pick_file = move |_| {
        busy.set(true);
        err_msg.set(None);
        spawn(async move {
            let res =
                tokio::task::spawn_blocking(|| -> Result<Option<FileHashResult>, CoreError> {
                    let Some(path) = rfd::FileDialog::new().pick_file() else {
                        return Ok(None);
                    };
                    hash::compute_file_hashes(&path).map(Some)
                })
                .await;
            match res {
                Ok(Ok(Some(h))) => result.set(Some(h)),
                Ok(Ok(None)) => {}
                Ok(Err(e)) => err_msg.set(Some(Msg::from(e))),
                Err(e) => err_msg.set(Some(Msg::plain(e.to_string()))),
            }
            busy.set(false);
        });
    };

    let current = result.read().clone();
    let exp_val = expected.read().clone();

    rsx! {
        ToolsGroup {
            title: txt.hash_title.to_string(),
            note: Some(txt.hash_note.to_string()),
            div { class: "tl-panel stack-2",
                div { class: "row gap-2",
                    button {
                        class: "btn btn-sm btn-primary",
                        disabled: *busy.read(),
                        onclick: pick_file,
                        if *busy.read() { "{txt.hash_computing}" } else { "{txt.hash_pick_file}" }
                    }
                }
                if let Some(err) = err_msg.read().clone() {
                    StatusBanner { text: err.text(en), tone: Tone::Danger }
                }
                if let Some(h) = current {
                    {
                        let badge = match hash::compare_hash(&h, &exp_val) {
                            HashCompareOutcome::Empty => None,
                            HashCompareOutcome::MatchesSha256 => Some(("badge badge-success", txt.hash_match_256)),
                            HashCompareOutcome::MatchesSha512 => Some(("badge badge-success", txt.hash_match_512)),
                            HashCompareOutcome::Mismatch => Some(("badge badge-danger", txt.hash_mismatch)),
                        };
                        rsx! {
                            div { class: "stack-1",
                                div { class: "text-xs text-muted", "{h.path.display()}" }
                                div { class: "text-xs mono", "SHA-256: {h.sha256}" }
                                div { class: "text-xs mono", "SHA-512: {h.sha512}" }
                                div { class: "row gap-2 wrap",
                                    input {
                                        class: "input grow",
                                        r#type: "text",
                                        value: "{exp_val}",
                                        placeholder: "{txt.hash_compare_placeholder}",
                                        "aria-label": "{txt.hash_compare_placeholder}",
                                        oninput: move |evt| expected.set(evt.value()),
                                    }
                                    if let Some((cls, label)) = badge {
                                        span { class: "{cls}", "{label}" }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
