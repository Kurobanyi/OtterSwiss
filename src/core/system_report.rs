//! Informe del sistema exportable (JSON y HTML) libre de datos personales (PII) y números de serie.

use std::fmt::Write as _;
use std::path::Path;

use serde::Serialize;

use crate::core::diagnostics::{self, BootCrashDiagnostics};
use crate::core::error::{CoreError, CoreResult};
use crate::core::hardware::profile::HardwareProfile;
use crate::core::optimize::drift::{self, DriftItem};
use crate::core::optimize::metrics::{self, SnapshotHistory};

#[derive(Debug, Clone, Serialize)]
pub struct DriftSummaryEntry {
    pub id: String,
    pub label: String,
    pub kind: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct DiagnosticsSummary {
    pub last_boot_ms: Option<u64>,
    pub kernel_power_41_30d: usize,
    pub bugcheck_1001_30d: usize,
    pub has_battery: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct SystemReport {
    pub app_version: String,
    pub generated_at_epoch: u64,
    pub hardware_tier: String,
    pub cpu_name: String,
    pub logical_cores: usize,
    pub ram_total_mb: u64,
    pub gpus: Vec<String>,
    pub storage_models: Vec<String>,
    pub is_laptop_or_battery: bool,
    pub metrics: SnapshotHistory,
    pub drift: Vec<DriftSummaryEntry>,
    pub diagnostics: DiagnosticsSummary,
}

/// Recopila un informe local sin incluir nombres de usuario, rutas personales, IPs ni seriales.
pub fn build_system_report() -> SystemReport {
    let hw = HardwareProfile::detect();
    let snapshots = metrics::load_snapshots().unwrap_or_default();
    let drift_items = drift::detect_drift_default().unwrap_or_default();
    let diag = diagnostics::run_boot_and_crash_diagnostics().ok();

    assemble_report(&hw, snapshots, &drift_items, diag.as_ref())
}

pub fn export_report_json(report: &SystemReport, path: &Path) -> CoreResult<()> {
    let json = serde_json::to_string_pretty(report)
        .map_err(|e| CoreError::Validation(format!("No se pudo serializar el informe: {e}")))?;
    std::fs::write(path, json).map_err(CoreError::sys("No se pudo guardar el informe JSON: "))
}

pub fn export_report_html(report: &SystemReport, path: &Path) -> CoreResult<()> {
    let html = render_report_html(report);
    std::fs::write(path, html).map_err(CoreError::sys("No se pudo guardar el informe HTML: "))
}

#[must_use]
pub fn render_report_html(report: &SystemReport) -> String {
    let mut out = String::with_capacity(2048);
    let _ = write!(
        out,
        "<!DOCTYPE html><html lang=\"es\"><head><meta charset=\"utf-8\">\
         <title>OtterSwiss System Report</title>\
         <style>body{{font-family:Segoe UI,sans-serif;max-width:860px;margin:24px auto;padding:0 16px;color:#1f2328}}\
         h1,h2{{border-bottom:1px solid #d0d7de;padding-bottom:6px}}\
         table{{border-collapse:collapse;width:100%;margin-bottom:16px}}\
         th,td{{border:1px solid #d0d7de;padding:8px;text-align:left}}th{{background:#f6f8fa}}</style>\
         </head><body><h1>OtterSwiss v{} — Informe del sistema (sin PII)</h1>",
        escape_html(&report.app_version)
    );
    let _ = write!(
        out,
        "<h2>Hardware</h2><table>\
         <tr><th>Nivel</th><td>{}</td></tr>\
         <tr><th>CPU</th><td>{} ({} hilos lógicos)</td></tr>\
         <tr><th>RAM</th><td>{} MB</td></tr>\
         <tr><th>GPUs</th><td>{}</td></tr>\
         <tr><th>Almacenamiento</th><td>{}</td></tr>\
         <tr><th>Portátil / batería</th><td>{}</td></tr></table>",
        escape_html(&report.hardware_tier),
        escape_html(&report.cpu_name),
        report.logical_cores,
        report.ram_total_mb,
        escape_html(&report.gpus.join(", ")),
        escape_html(&report.storage_models.join(", ")),
        if report.is_laptop_or_battery {
            "Sí"
        } else {
            "No"
        }
    );
    let _ = write!(
        out,
        "<h2>Diagnóstico (últimos 30 días)</h2><table>\
         <tr><th>Último arranque (Evento 100)</th><td>{}</td></tr>\
         <tr><th>Cierres Kernel-Power 41</th><td>{}</td></tr>\
         <tr><th>Pantallazos BugCheck 1001</th><td>{}</td></tr></table>",
        report
            .diagnostics
            .last_boot_ms
            .map_or_else(|| "N/D".to_string(), |ms| format!("{ms} ms")),
        report.diagnostics.kernel_power_41_30d,
        report.diagnostics.bugcheck_1001_30d
    );
    let _ = write!(out, "<h2>Drift detectado ({})</h2>", report.drift.len());
    if report.drift.is_empty() {
        out.push_str("<p>Sin cambios revertidos externamente.</p>");
    } else {
        out.push_str("<ul>");
        for d in &report.drift {
            let _ = write!(
                out,
                "<li><strong>{}</strong> [{}] — {}</li>",
                escape_html(&d.label),
                escape_html(&d.kind),
                escape_html(&d.id)
            );
        }
        out.push_str("</ul>");
    }
    out.push_str("</body></html>");
    out
}

fn assemble_report(
    hw: &HardwareProfile,
    metrics: SnapshotHistory,
    drift_items: &[DriftItem],
    diag: Option<&BootCrashDiagnostics>,
) -> SystemReport {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);

    let drift = drift_items
        .iter()
        .map(|d| DriftSummaryEntry {
            id: d.tweak_id.to_string(),
            label: d.label.to_string(),
            kind: d.kind_badge.to_string(),
        })
        .collect();

    let diagnostics = match diag {
        Some(d) => DiagnosticsSummary {
            last_boot_ms: d.last_boot_ms,
            kernel_power_41_30d: d.kernel_power_count,
            bugcheck_1001_30d: d.bugcheck_count,
            has_battery: d.has_battery,
        },
        None => DiagnosticsSummary {
            last_boot_ms: None,
            kernel_power_41_30d: 0,
            bugcheck_1001_30d: 0,
            has_battery: hw.is_laptop_or_battery,
        },
    };

    SystemReport {
        app_version: env!("CARGO_PKG_VERSION").to_string(),
        generated_at_epoch: now,
        hardware_tier: format!("{:?}", hw.tier),
        cpu_name: hw.cpu_name.clone(),
        logical_cores: hw.logical_cores,
        ram_total_mb: hw.total_ram_mb,
        gpus: hw.gpu_names.clone(),
        storage_models: hw.storage_drives.clone(),
        is_laptop_or_battery: hw.is_laptop_or_battery,
        metrics,
        drift,
        diagnostics,
    }
}

fn escape_html(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn html_escapa_caracteres_especiales_y_no_incluye_seriales() {
        let rep = SystemReport {
            app_version: "6.4.0".into(),
            generated_at_epoch: 1,
            hardware_tier: "MidRange".into(),
            cpu_name: "Test <CPU> & Co".into(),
            logical_cores: 16,
            ram_total_mb: 32768,
            gpus: vec!["GPU Demo".into()],
            storage_models: vec!["NVMe SSD".into()],
            is_laptop_or_battery: false,
            metrics: SnapshotHistory::default(),
            drift: Vec::new(),
            diagnostics: DiagnosticsSummary {
                last_boot_ms: Some(12345),
                kernel_power_41_30d: 0,
                bugcheck_1001_30d: 0,
                has_battery: false,
            },
        };
        let html = render_report_html(&rep);
        assert!(html.contains("Test &lt;CPU&gt; &amp; Co"));
        assert!(html.contains("12345 ms"));
        assert!(!html.contains("SerialNumber"));
    }
}
