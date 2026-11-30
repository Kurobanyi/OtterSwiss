use dioxus::desktop::use_window;
use dioxus::prelude::*;

use crate::core::cli;
use crate::core::platform::elevation;
use crate::core::security::authenticode::SignatureTrust;
use crate::core::startup::{
    self, SafetyAdvice, SafetyReason, StartupDryRun, StartupEntry, StartupMechanism, StartupOrigin,
    StartupRegHive, StartupRegView, StartupScanResult, StartupScope, StartupState,
    TaskStartupTrigger,
};
use crate::core::sys_tools::open_folder_in_explorer;
use crate::ui::components::{ConfirmDialog, EmptyState, InfoBar, LoadingState, StatusBanner, Tone};
use crate::ui::i18n::startup::StartupStrings;
use crate::ui::i18n::{Lang, Msg, strings};
use crate::ui::task::run_blocking;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum OriginFilter {
    All,
    Registry,
    Folders,
    Tasks,
    Services,
}

type Status = Option<(Msg, Tone)>;

#[derive(Clone, Copy, PartialEq)]
struct StartupSignals {
    scan: Signal<StartupScanResult>,
    loaded: Signal<bool>,
    is_working: Signal<bool>,
    has_backup: Signal<bool>,
    status_msg: Signal<Status>,
    pending_dry_run: Signal<Option<(StartupEntry, StartupDryRun)>>,
    confirm_rollback: Signal<bool>,
}

fn matches_filter(
    entry: &StartupEntry,
    filter: OriginFilter,
    show_critical: bool,
    query: &str,
) -> bool {
    if !show_critical && entry.safety == SafetyAdvice::DoNotTouch {
        return false;
    }

    let origin_ok = matches!(
        (filter, &entry.origin),
        (OriginFilter::All, _)
            | (OriginFilter::Registry, StartupOrigin::RegistryRun { .. })
            | (OriginFilter::Folders, StartupOrigin::StartupFolder { .. })
            | (OriginFilter::Tasks, StartupOrigin::ScheduledTask { .. })
            | (OriginFilter::Services, StartupOrigin::WindowsService { .. })
    );
    if !origin_ok {
        return false;
    }

    let q = query.trim().to_ascii_lowercase();
    if q.is_empty() {
        return true;
    }

    entry.name.to_ascii_lowercase().contains(&q)
        || entry.command_raw.to_ascii_lowercase().contains(&q)
        || entry
            .publisher
            .as_deref()
            .is_some_and(|p| p.to_ascii_lowercase().contains(&q))
}

fn origin_label(origin: &StartupOrigin, txt: &StartupStrings) -> String {
    match origin {
        StartupOrigin::RegistryRun {
            hive,
            view,
            is_run_once,
            ..
        } => {
            let h = match hive {
                StartupRegHive::Hkcu => "HKCU",
                StartupRegHive::Hklm => "HKLM",
            };
            let v = match view {
                StartupRegView::Native64 => "",
                StartupRegView::Wow64_32 => " (32-bit)",
            };
            let k = if *is_run_once { " RunOnce" } else { " Run" };
            format!("{} — {h}{k}{v}", txt.origin_registry)
        }
        StartupOrigin::StartupFolder { scope, .. } => match scope {
            StartupScope::User => txt.origin_folder_user.to_string(),
            StartupScope::Machine => txt.origin_folder_machine.to_string(),
        },
        StartupOrigin::ScheduledTask { trigger, .. } => match trigger {
            TaskStartupTrigger::Boot => txt.origin_task_boot.to_string(),
            TaskStartupTrigger::Logon => txt.origin_task_logon.to_string(),
        },
        StartupOrigin::WindowsService { service_name, .. } => {
            format!("{} ({service_name})", txt.origin_service)
        }
    }
}

fn state_label(state: StartupState, txt: &StartupStrings) -> &'static str {
    match state {
        StartupState::Enabled => txt.state_enabled,
        StartupState::Disabled => txt.state_disabled,
        StartupState::DelayedAutoStart => txt.state_delayed,
    }
}

fn state_badge_class(state: StartupState) -> &'static str {
    match state {
        StartupState::Enabled => "badge badge-success",
        StartupState::DelayedAutoStart => "badge badge-info",
        StartupState::Disabled => "badge badge-warning",
    }
}

fn signature_label(trust: SignatureTrust, txt: &StartupStrings) -> &'static str {
    match trust {
        SignatureTrust::SignedTrusted => txt.sig_trusted,
        SignatureTrust::SignedUntrusted => txt.sig_untrusted,
        SignatureTrust::Unsigned => txt.sig_unsigned,
        SignatureTrust::Unknown => txt.sig_unknown,
    }
}

fn signature_badge_class(trust: SignatureTrust) -> &'static str {
    match trust {
        SignatureTrust::SignedTrusted => "badge badge-success",
        SignatureTrust::SignedUntrusted => "badge badge-danger",
        SignatureTrust::Unsigned => "badge badge-warning",
        SignatureTrust::Unknown => "badge",
    }
}

fn reason_text(reason: SafetyReason, txt: &StartupStrings) -> &'static str {
    match reason {
        SafetyReason::CriticalWindowsService => txt.reason_critical_service,
        SafetyReason::SystemDriver => txt.reason_system_driver,
        SafetyReason::WindowsMaintenanceTask => txt.reason_windows_task,
        SafetyReason::CoreWindowsComponent => txt.reason_core_component,
        SafetyReason::SecuritySoftware => txt.reason_security_software,
    }
}

fn mechanism_label(mech: StartupMechanism, txt: &StartupStrings) -> &'static str {
    match mech {
        StartupMechanism::StartupApprovedRegistry => txt.mech_approved_reg,
        StartupMechanism::StartupApprovedFolder => txt.mech_approved_folder,
        StartupMechanism::RunOnceBackup => txt.mech_runonce_backup,
        StartupMechanism::RunOnceRestore => txt.mech_runonce_restore,
        StartupMechanism::TaskSchedulerCom => txt.mech_task_com,
        StartupMechanism::ServiceControlManager => txt.mech_scm,
    }
}

fn origin_icon(origin: &StartupOrigin) -> &'static str {
    match origin {
        StartupOrigin::RegistryRun { .. } => "\u{E943}",
        StartupOrigin::StartupFolder { .. } => "\u{E8B7}",
        StartupOrigin::ScheduledTask { .. } => "\u{E823}",
        StartupOrigin::WindowsService { .. } => "\u{E90F}",
    }
}

fn refresh_startup_list(mut sig: StartupSignals) {
    sig.is_working.set(true);
    spawn(async move {
        let res = tokio::task::spawn_blocking(|| {
            let scan = startup::scan_startup_entries();
            let backup = startup::has_any_accessible_backup();
            (scan, backup)
        })
        .await;

        if let Ok((data, backup)) = res {
            sig.scan.set(data);
            sig.has_backup.set(backup);
        }
        sig.loaded.set(true);
        sig.is_working.set(false);
    });
}

fn execute_toggle(mut sig: StartupSignals, entry: StartupEntry, enable: bool) {
    sig.is_working.set(true);
    sig.status_msg.set(None);
    spawn(async move {
        let name = entry.name.clone();
        let res = run_blocking(move || startup::apply_toggle(&entry, enable)).await;
        match res {
            Ok(new_state) => {
                sig.status_msg.set(Some((
                    Msg::new(move |en| {
                        let txt = strings(en).startup;
                        (txt.toggle_applied)(&name, &state_label(new_state, txt))
                    }),
                    Tone::Success,
                )));
                refresh_startup_list(sig);
            }
            Err(e) => {
                sig.status_msg.set(Some((e, Tone::Danger)));
                sig.is_working.set(false);
            }
        }
    });
}

fn execute_rollback(mut sig: StartupSignals) {
    sig.is_working.set(true);
    sig.status_msg.set(None);
    spawn(async move {
        let res = tokio::task::spawn_blocking(startup::rollback_accessible).await;
        match res {
            Ok(rb) if rb.failed_items.is_empty() => {
                let n = rb.restored;
                sig.status_msg.set(Some((
                    Msg::new(move |en| (strings(en).startup.rollback_done)(&n)),
                    Tone::Success,
                )));
            }
            Ok(rb) => {
                let ok_n = rb.restored;
                let err_n = rb.failed_items.len();
                let detail = rb.failed_items.join(" | ");
                sig.status_msg.set(Some((
                    Msg::new(move |en| {
                        let base = (strings(en).startup.rollback_partial)(&ok_n, &err_n);
                        format!("{base} ({detail})")
                    }),
                    Tone::Warning,
                )));
            }
            Err(e) => {
                sig.status_msg
                    .set(Some((Msg::plain(e.to_string()), Tone::Danger)));
            }
        }
        refresh_startup_list(sig);
    });
}

#[component]
pub fn StartupView() -> Element {
    let en = use_context::<Signal<Lang>>().read().is_en();
    let base = strings(en);
    let txt = base.startup;
    let is_elevated = use_hook(|| elevation::is_elevated().unwrap_or(false));

    let scan = use_signal(StartupScanResult::default);
    let loaded = use_signal(|| false);
    let is_working = use_signal(|| false);
    let has_backup = use_signal(|| false);
    let status_msg = use_signal(|| None::<(Msg, Tone)>);
    let pending_dry_run = use_signal(|| None::<(StartupEntry, StartupDryRun)>);
    let confirm_rollback = use_signal(|| false);

    let mut filter = use_signal(|| OriginFilter::All);
    let mut show_critical = use_signal(|| false);
    let mut search = use_signal(String::new);

    let sig = StartupSignals {
        scan,
        loaded,
        is_working,
        has_backup,
        status_msg,
        pending_dry_run,
        confirm_rollback,
    };

    use_hook(move || refresh_startup_list(sig));

    let scan_data = scan();
    let total_count = scan_data.entries.len();
    let query_text = search();
    let filtered: Vec<StartupEntry> = scan_data
        .entries
        .iter()
        .filter(|e| matches_filter(e, filter(), show_critical(), &query_text))
        .cloned()
        .collect();
    let shown_count = filtered.len();
    let showing_text = (txt.showing_entries)(&shown_count, &total_count);
    let warnings_text = scan_data.warnings.join(" • ");

    rsx! {
        div { class: "content-body",
            if let Some((msg, tone)) = status_msg() {
                StatusBanner {
                    tone: tone,
                    text: msg.text(en),
                }
            }

            if !warnings_text.is_empty() {
                InfoBar {
                    tone: Tone::Warning,
                    title: txt.scan_warnings_title.to_string(),
                    message: warnings_text,
                    action: None,
                }
            }

            div { class: "stack-2",
                div { class: "stack-1",
                    div { class: "section-title", "{txt.section_title}" }
                    div { class: "text-xs text-muted", "{showing_text}" }
                }

                div { class: "tl-panel",
                    div { class: "tl-toolbar",
                        input {
                            class: "input grow-wide",
                            r#type: "text",
                            placeholder: txt.search_placeholder,
                            "aria-label": txt.search_placeholder,
                            value: "{query_text}",
                            oninput: move |ev| search.set(ev.value()),
                        }
                        label { class: "row clickable text-xs",
                            input {
                                r#type: "checkbox",
                                checked: show_critical(),
                                onchange: move |ev| show_critical.set(ev.checked()),
                            }
                            span { "{txt.show_critical}" }
                        }
                        button {
                            class: "btn btn-sm",
                            disabled: is_working(),
                            onclick: move |_| refresh_startup_list(sig),
                            span { class: "fluent-icon", "aria-hidden": "true", "\u{E72C} " }
                            "{base.reload_list}"
                        }
                        if has_backup() {
                            button {
                                class: "btn btn-sm",
                                disabled: is_working(),
                                onclick: move |_| {
                                    let mut c = confirm_rollback;
                                    c.set(true);
                                },
                                "{txt.revert_changes}"
                            }
                        }
                    }

                    div { class: "tl-toolbar",
                        div { class: "arc-segmented", role: "group",
                            FilterChip {
                                label: txt.filter_all,
                                active: filter() == OriginFilter::All,
                                on_click: move |_| filter.set(OriginFilter::All),
                            }
                            FilterChip {
                                label: txt.filter_registry,
                                active: filter() == OriginFilter::Registry,
                                on_click: move |_| filter.set(OriginFilter::Registry),
                            }
                            FilterChip {
                                label: txt.filter_folders,
                                active: filter() == OriginFilter::Folders,
                                on_click: move |_| filter.set(OriginFilter::Folders),
                            }
                            FilterChip {
                                label: txt.filter_tasks,
                                active: filter() == OriginFilter::Tasks,
                                on_click: move |_| filter.set(OriginFilter::Tasks),
                            }
                            FilterChip {
                                label: txt.filter_services,
                                active: filter() == OriginFilter::Services,
                                on_click: move |_| filter.set(OriginFilter::Services),
                            }
                        }
                    }

                    if !loaded() || (is_working() && total_count == 0) {
                        LoadingState { message: txt.loading_entries.to_string() }
                    } else if filtered.is_empty() {
                        EmptyState {
                            title: txt.empty_title.to_string(),
                            description: txt.empty_hint.to_string(),
                        }
                    } else {
                        div { class: "tl-rows",
                            for entry in filtered {
                                StartupRow {
                                    key: "{entry.id}",
                                    entry: entry,
                                    en: en,
                                    working: is_working(),
                                    on_toggle_click: move |(item, enable)| {
                                        let dry = startup::preview_toggle(&item, enable);
                                        let mut p = pending_dry_run;
                                        p.set(Some((item, dry)));
                                    },
                                }
                            }
                        }
                    }
                }
            }

            if let Some((entry, dry)) = pending_dry_run() {
                DryRunModal {
                    entry: entry,
                    dry: dry,
                    en: en,
                    is_elevated: is_elevated,
                    on_cancel: move |_| {
                        let mut p = pending_dry_run;
                        p.set(None);
                    },
                    on_confirm: move |(item, enable)| {
                        let mut p = pending_dry_run;
                        p.set(None);
                        execute_toggle(sig, item, enable);
                    },
                }
            }

            if confirm_rollback() {
                ConfirmDialog {
                    title: txt.confirm_revert_title.to_string(),
                    subtitle: None,
                    confirm_label: txt.revert_changes.to_string(),
                    cancel_label: base.cancel.to_string(),
                    tone: Tone::Warning,
                    on_cancel: move |_| {
                        let mut c = confirm_rollback;
                        c.set(false);
                    },
                    on_confirm: move |_| {
                        let mut c = confirm_rollback;
                        c.set(false);
                        execute_rollback(sig);
                    },
                    p { class: "text-xs", "{txt.confirm_revert_desc}" }
                }
            }
        }
    }
}

#[component]
fn FilterChip(label: &'static str, active: bool, on_click: EventHandler<()>) -> Element {
    rsx! {
        button {
            class: "btn btn-sm",
            "aria-pressed": if active { "true" } else { "false" },
            onclick: move |_| on_click.call(()),
            "{label}"
        }
    }
}

#[component]
fn StartupRow(
    entry: StartupEntry,
    en: bool,
    working: bool,
    on_toggle_click: EventHandler<(StartupEntry, bool)>,
) -> Element {
    let base = strings(en);
    let txt = base.startup;
    let is_disabled = entry.state == StartupState::Disabled;
    let next_enable = is_disabled;
    let action_label = if is_disabled {
        txt.action_enable
    } else {
        txt.action_disable
    };
    let origin_text = origin_label(&entry.origin, txt);
    let st_label = state_label(entry.state, txt);
    let st_cls = state_badge_class(entry.state);
    let sig_label = signature_label(entry.signature_trust, txt);
    let sig_cls = signature_badge_class(entry.signature_trust);
    let pub_text = entry.publisher.as_deref().unwrap_or(txt.no_publisher);
    let icon = origin_icon(&entry.origin);
    let open_target = entry
        .executable_path
        .clone()
        .or_else(|| match &entry.origin {
            StartupOrigin::StartupFolder { item_path, .. } => Some(item_path.clone()),
            _ => None,
        });
    let is_critical = entry.safety == SafetyAdvice::DoNotTouch;
    let reason_msg = entry.safety_reason.map(|r| reason_text(r, txt));

    rsx! {
        div { class: "tl-row",
            div { class: "tl-row-main",
                span { class: "tl-icon fluent-icon", "aria-hidden": "true", "{icon}" }
                div { class: "grow min-w-0",
                    div { class: "row wrap",
                        span { class: "fw-semibold", "{entry.name}" }
                        span { class: st_cls, "{st_label}" }
                        if is_critical {
                            span { class: "badge badge-danger", "{txt.do_not_touch}" }
                        }
                        span { class: sig_cls, "{sig_label}" }
                    }
                    div { class: "text-xs text-muted mt-1", "{origin_text} • {pub_text}" }
                    div { class: "text-xs text-muted mono unx-path", "{entry.command_raw}" }
                    if let Some(reason) = reason_msg {
                        div { class: "text-xs text-muted", "{reason}" }
                    }
                }
            }
            div { class: "tl-status",
                if let Some(folder_target) = open_target {
                    button {
                        class: "btn btn-sm btn-ghost",
                        disabled: working,
                        onclick: move |_| {
                            open_folder_in_explorer(&folder_target);
                        },
                        "{base.open_folder}"
                    }
                }
                button {
                    class: if is_disabled { "btn btn-sm btn-primary" } else if is_critical { "btn btn-sm btn-danger" } else { "btn btn-sm" },
                    disabled: working,
                    onclick: move |_| on_toggle_click.call((entry.clone(), next_enable)),
                    "{action_label}"
                }
            }
        }
    }
}

#[component]
fn DryRunModal(
    entry: StartupEntry,
    dry: StartupDryRun,
    en: bool,
    is_elevated: bool,
    on_cancel: EventHandler<()>,
    on_confirm: EventHandler<(StartupEntry, bool)>,
) -> Element {
    let base = strings(en);
    let txt = base.startup;
    let shell_txt = base.shell;
    let window = use_window();

    let title = if dry.target_enable {
        (txt.preview_enable_title)(&dry.entry_name)
    } else {
        (txt.preview_disable_title)(&dry.entry_name)
    };
    let confirm_label = if dry.target_enable {
        txt.action_enable
    } else {
        txt.action_disable
    };
    let mech_text = mechanism_label(dry.mechanism, txt);
    let transition = format!(
        "{} → {}",
        state_label(dry.current_state, txt),
        state_label(dry.next_state, txt)
    );
    let tone = if dry.is_critical_warning && !dry.target_enable {
        Tone::Danger
    } else {
        Tone::Warning
    };
    let needs_uac = dry.requires_elevation && !is_elevated;

    rsx! {
        ConfirmDialog {
            title: title,
            subtitle: Some(txt.preview_subtitle.to_string()),
            confirm_label: confirm_label.to_string(),
            cancel_label: base.cancel.to_string(),
            tone: tone,
            wide: true,
            on_cancel: move |_| on_cancel.call(()),
            on_confirm: move |_| on_confirm.call((entry.clone(), dry.target_enable)),
            div { class: "stack-2 text-xs",
                p {
                    strong { "{txt.preview_mechanism_label} " }
                    span { "{mech_text}" }
                }
                p {
                    strong { "{txt.preview_target_label} " }
                    span { class: "mono", "{dry.target_detail}" }
                }
                p {
                    strong { "{txt.preview_transition_label} " }
                    span { "{transition}" }
                }
            }
            if dry.is_critical_warning && !dry.target_enable {
                InfoBar {
                    tone: Tone::Danger,
                    title: txt.do_not_touch.to_string(),
                    message: dry
                        .safety_reason
                        .map(|r| reason_text(r, txt))
                        .unwrap_or(txt.preview_critical_warning)
                        .to_string(),
                    action: None,
                }
            }
            if needs_uac {
                InfoBar {
                    tone: Tone::Warning,
                    title: shell_txt.standard_mode.to_string(),
                    message: txt.preview_elevation_needed.to_string(),
                    action: rsx! {
                        button {
                            class: "btn btn-sm",
                            onclick: move |_| {
                                if elevation::relaunch_as_admin(&[cli::ELEVATED]).is_ok() {
                                    window.close();
                                }
                            },
                            "{shell_txt.relaunch_as_admin}"
                        }
                    },
                }
            }
        }
    }
}
