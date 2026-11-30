//! IN-02: textos de la vista hardware y salud de almacenamiento (S.M.A.R.T. / NVMe).
//! Un campo por texto; el compilador exige los dos idiomas.

pub struct HardwareStrings {
    pub arch: &'static str,
    pub board: &'static str,
    pub build: &'static str,
    pub copied: &'static str,
    pub copy_summary: &'static str,
    pub cores: &'static str,
    pub could_not_read_the_hardware: &'static str,
    pub empty_slot: &'static str,
    pub export_json: &'static str,
    pub graphics: &'static str,
    pub instruction_sets: &'static str,
    pub model: &'static str,
    pub motherboard_bios: &'static str,
    pub processor: &'static str,
    pub revision: &'static str,
    pub scanning_cpu_smbios_dxgi: &'static str,
    pub slots_in_use: &'static str,
    pub some_data_could_not_be: &'static str,
    pub storage: &'static str,
    pub system: &'static str,
    pub temperature: &'static str,
    pub total: &'static str,
    pub vendor: &'static str,
    pub windows: &'static str,
    pub summary_board: &'static str,
    pub summary_gpu_none: &'static str,
    pub disk: fn(&dyn std::fmt::Display) -> String,
    pub saved: fn(&dyn std::fmt::Display) -> String,
    pub health_title: &'static str,
    pub health_reload: &'static str,
    pub health_loading: &'static str,
    pub health_verdict_good: &'static str,
    pub health_verdict_warning: &'static str,
    pub health_verdict_critical: &'static str,
    pub health_verdict_unavailable: &'static str,
    pub rule_healthy_nvme: &'static str,
    pub rule_healthy_sata: &'static str,
    pub rule_nvme_crit_warn: fn(&dyn std::fmt::Display) -> String,
    pub rule_nvme_media_err: fn(&dyn std::fmt::Display) -> String,
    pub rule_nvme_low_spare: fn(&dyn std::fmt::Display, &dyn std::fmt::Display) -> String,
    pub rule_nvme_endurance: fn(&dyn std::fmt::Display) -> String,
    pub rule_nvme_high_wear: fn(&dyn std::fmt::Display) -> String,
    pub rule_nvme_spare_near: fn(&dyn std::fmt::Display, &dyn std::fmt::Display) -> String,
    pub rule_sata_predict: &'static str,
    pub rule_sata_uncorr: fn(&dyn std::fmt::Display) -> String,
    pub rule_sata_pending: fn(&dyn std::fmt::Display) -> String,
    pub rule_sata_realloc_crit: fn(&dyn std::fmt::Display) -> String,
    pub rule_sata_realloc_warn: fn(&dyn std::fmt::Display) -> String,
    pub rule_sata_events: fn(&dyn std::fmt::Display) -> String,
    pub rule_sata_crc: fn(&dyn std::fmt::Display) -> String,
    pub rule_unavail_admin: &'static str,
    pub rule_unavail_bus: &'static str,
    pub rule_unavail_nodata: &'static str,
    pub metric_percentage_used: fn(&dyn std::fmt::Display) -> String,
    pub metric_available_spare: fn(&dyn std::fmt::Display, &dyn std::fmt::Display) -> String,
    pub metric_media_errors: fn(&dyn std::fmt::Display) -> String,
    pub metric_power_on_hours: fn(&dyn std::fmt::Display) -> String,
    pub metric_power_cycles: fn(&dyn std::fmt::Display) -> String,
    pub metric_temperature: fn(&dyn std::fmt::Display) -> String,
    pub metric_reallocated: fn(&dyn std::fmt::Display) -> String,
    pub metric_pending: fn(&dyn std::fmt::Display) -> String,
    pub metric_uncorrectable: fn(&dyn std::fmt::Display) -> String,
    pub metric_crc: fn(&dyn std::fmt::Display) -> String,
    pub smart_details_toggle: &'static str,
    pub smart_attr_line: fn(
        &dyn std::fmt::Display,
        &dyn std::fmt::Display,
        &dyn std::fmt::Display,
        &dyn std::fmt::Display,
    ) -> String,
}

pub static ES: HardwareStrings = HardwareStrings {
    arch: "Arquitectura",
    board: "Placa base",
    build: "Compilación",
    copied: "Resumen copiado al portapapeles.",
    copy_summary: "Copiar resumen",
    summary_board: "Placa",
    summary_gpu_none: "No detectada",
    cores: "Núcleos",
    could_not_read_the_hardware: "No se pudo leer el hardware",
    empty_slot: "Ranura libre",
    export_json: "Exportar JSON",
    graphics: "Gráficos",
    instruction_sets: "Instrucciones",
    model: "Modelo",
    motherboard_bios: "Placa base y BIOS",
    processor: "Procesador",
    revision: "Revisión",
    scanning_cpu_smbios_dxgi: "Analizando CPU, SMBIOS y DXGI…",
    slots_in_use: "Ranuras ocupadas",
    some_data_could_not_be: "Algunos datos no se pudieron leer",
    storage: "Almacenamiento",
    system: "Sistema",
    temperature: "Temperatura",
    total: "Total",
    vendor: "Fabricante",
    windows: "Windows",
    disk: |n| format!("Disco {n}"),
    saved: |path| format!("Guardado en {path}"),
    health_title: "Salud de discos (S.M.A.R.T. / NVMe)",
    health_reload: "Actualizar salud",
    health_loading: "Consultando telemetría de discos…",
    health_verdict_good: "Bien",
    health_verdict_warning: "Atención",
    health_verdict_critical: "Crítico",
    health_verdict_unavailable: "No disponible",
    rule_healthy_nvme: "Unidad NVMe en buen estado sin errores de medio ni desgaste excesivo.",
    rule_healthy_sata: "Atributos S.M.A.R.T. normales sin sectores reasignados ni pendientes.",
    rule_nvme_crit_warn: |code| {
        format!("Advertencia crítica reportada por el controlador NVMe (código 0x{code}).")
    },
    rule_nvme_media_err: |n| {
        format!("Se detectaron {n} errores de integridad de datos en el medio.")
    },
    rule_nvme_low_spare: |spare, thr| {
        format!("Espacio de reserva crítico: {spare}% (umbral mínimo: {thr}%).")
    },
    rule_nvme_endurance: |pct| {
        format!("Límite de durabilidad alcanzado: vida útil usada al {pct}%.")
    },
    rule_nvme_high_wear: |pct| {
        format!("Desgaste elevado de escritura: {pct}% de vida estimada consumida.")
    },
    rule_nvme_spare_near: |spare, thr| {
        format!("Reserva de bloques cerca del límite: {spare}% (umbral: {thr}%).")
    },
    rule_sata_predict: "El controlador predice fallo inminente de la unidad.",
    rule_sata_uncorr: |n| {
        format!(
            "Se detectaron {n} sectores incorregibles durante operaciones de lectura/escritura."
        )
    },
    rule_sata_pending: |n| format!("{n} sectores inestables pendientes de reasignación."),
    rule_sata_realloc_crit: |n| {
        format!("Recuento crítico de sectores reasignados ({n} sectores defectuosos).")
    },
    rule_sata_realloc_warn: |n| {
        format!("Se han reasignado {n} sectores; vigilar si el recuento aumenta.")
    },
    rule_sata_events: |n| format!("{n} operaciones de reasignación de sectores completadas."),
    rule_sata_crc: |n| {
        format!("{n} errores CRC de comunicación UltraDMA (posible cable o puerto defectuoso).")
    },
    rule_unavail_admin: "Se requieren permisos de administrador para consultar S.M.A.R.T. directo.",
    rule_unavail_bus: "El controlador o puerto (USB/RAID/Virtual) no expone telemetría S.M.A.R.T.",
    rule_unavail_nodata: "El dispositivo no devolvió registros de salud S.M.A.R.T.",
    metric_percentage_used: |pct| format!("Vida usada: {pct}%"),
    metric_available_spare: |spare, thr| format!("Reserva: {spare}% (mín: {thr}%)"),
    metric_media_errors: |n| format!("Errores de medio: {n}"),
    metric_power_on_hours: |h| format!("Horas encendido: {h} h"),
    metric_power_cycles: |c| format!("Ciclos de encendido: {c}"),
    metric_temperature: |t| format!("Temperatura: {t} °C"),
    metric_reallocated: |n| format!("Sectores reasignados: {n}"),
    metric_pending: |n| format!("Sectores pendientes: {n}"),
    metric_uncorrectable: |n| format!("Sectores incorregibles: {n}"),
    metric_crc: |n| format!("Errores CRC: {n}"),
    smart_details_toggle: "Detalles S.M.A.R.T.",
    smart_attr_line: |cur, worst, thr, raw| {
        format!("Actual {cur} • Peor {worst} • Umbral {thr} • Bruto {raw}")
    },
};

pub static EN: HardwareStrings = HardwareStrings {
    arch: "Architecture",
    board: "Motherboard",
    build: "Build",
    copied: "Summary copied to the clipboard.",
    copy_summary: "Copy summary",
    summary_board: "Board",
    summary_gpu_none: "Not detected",
    cores: "Cores",
    could_not_read_the_hardware: "Could not read the hardware",
    empty_slot: "Empty slot",
    export_json: "Export JSON",
    graphics: "Graphics",
    instruction_sets: "Instruction sets",
    model: "Model",
    motherboard_bios: "Motherboard and BIOS",
    processor: "Processor",
    revision: "Revision",
    scanning_cpu_smbios_dxgi: "Scanning CPU, SMBIOS and DXGI…",
    slots_in_use: "Slots in use",
    some_data_could_not_be: "Some data could not be read",
    storage: "Storage",
    system: "System",
    temperature: "Temperature",
    total: "Total",
    vendor: "Vendor",
    windows: "Windows",
    disk: |n| format!("Disk {n}"),
    saved: |path| format!("Saved to {path}"),
    health_title: "Drive Health (S.M.A.R.T. / NVMe)",
    health_reload: "Reload health",
    health_loading: "Querying drive telemetry…",
    health_verdict_good: "Good",
    health_verdict_warning: "Warning",
    health_verdict_critical: "Critical",
    health_verdict_unavailable: "Unavailable",
    rule_healthy_nvme: "NVMe drive is healthy with no media errors or critical wear.",
    rule_healthy_sata: "S.M.A.R.T. attributes are normal with no reallocated or pending sectors.",
    rule_nvme_crit_warn: |code| {
        format!("Critical warning flag reported by NVMe controller (code 0x{code}).")
    },
    rule_nvme_media_err: |n| format!("{n} data integrity media errors detected."),
    rule_nvme_low_spare: |spare, thr| {
        format!("Critical available spare: {spare}% (threshold: {thr}%).")
    },
    rule_nvme_endurance: |pct| format!("Endurance limit reached: estimated life used is {pct}%."),
    rule_nvme_high_wear: |pct| format!("High write wear: {pct}% of estimated endurance consumed."),
    rule_nvme_spare_near: |spare, thr| {
        format!("Spare blocks near threshold: {spare}% (threshold: {thr}%).")
    },
    rule_sata_predict: "Hardware failure predicted by controller.",
    rule_sata_uncorr: |n| {
        format!("{n} uncorrectable sectors detected during read/write operations.")
    },
    rule_sata_pending: |n| format!("{n} unstable sectors pending reallocation."),
    rule_sata_realloc_crit: |n| format!("Critical reallocated sector count ({n} damaged sectors)."),
    rule_sata_realloc_warn: |n| {
        format!("{n} reallocated sectors found; monitor if this count increases.")
    },
    rule_sata_events: |n| format!("{n} sector reallocation attempts completed."),
    rule_sata_crc: |n| format!("{n} UltraDMA CRC communication errors (check SATA cable/port)."),
    rule_unavail_admin: "Administrator rights required to query raw S.M.A.R.T. data.",
    rule_unavail_bus: "Controller or bus (USB/RAID/Virtual) does not expose S.M.A.R.T. telemetry.",
    rule_unavail_nodata: "Drive returned no S.M.A.R.T. health records.",
    metric_percentage_used: |pct| format!("Wear used: {pct}%"),
    metric_available_spare: |spare, thr| format!("Spare: {spare}% (min: {thr}%)"),
    metric_media_errors: |n| format!("Media errors: {n}"),
    metric_power_on_hours: |h| format!("Power-on: {h} h"),
    metric_power_cycles: |c| format!("Power cycles: {c}"),
    metric_temperature: |t| format!("Temperature: {t} °C"),
    metric_reallocated: |n| format!("Reallocated sectors: {n}"),
    metric_pending: |n| format!("Pending sectors: {n}"),
    metric_uncorrectable: |n| format!("Uncorrectable sectors: {n}"),
    metric_crc: |n| format!("CRC errors: {n}"),
    smart_details_toggle: "S.M.A.R.T. details",
    smart_attr_line: |cur, worst, thr, raw| {
        format!("Current {cur} • Worst {worst} • Threshold {thr} • Raw {raw}")
    },
};

#[cfg(test)]
mod tests {
    use super::*;

    /// Ningún texto vacío en ningún idioma.
    #[test]
    fn textos_completos() {
        for s in [&ES, &EN] {
            for f in [
                s.arch,
                s.board,
                s.build,
                s.copied,
                s.copy_summary,
                s.cores,
                s.could_not_read_the_hardware,
                s.empty_slot,
                s.export_json,
                s.graphics,
                s.instruction_sets,
                s.model,
                s.motherboard_bios,
                s.processor,
                s.revision,
                s.scanning_cpu_smbios_dxgi,
                s.slots_in_use,
                s.some_data_could_not_be,
                s.storage,
                s.system,
                s.temperature,
                s.total,
                s.vendor,
                s.windows,
                s.summary_board,
                s.summary_gpu_none,
                s.health_title,
                s.health_reload,
                s.health_loading,
                s.health_verdict_good,
                s.health_verdict_warning,
                s.health_verdict_critical,
                s.health_verdict_unavailable,
                s.rule_healthy_nvme,
                s.rule_healthy_sata,
                s.rule_sata_predict,
                s.rule_unavail_admin,
                s.rule_unavail_bus,
                s.rule_unavail_nodata,
                s.smart_details_toggle,
            ] {
                assert!(!f.trim().is_empty());
                assert!(!f.contains("..."), "usar «…»: {f}");
            }
        }
    }
}
