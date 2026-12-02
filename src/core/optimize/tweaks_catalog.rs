use crate::core::hardware::profile::HardwareTier;
use serde::{Deserialize, Serialize};

pub use crate::core::platform::registry::RegHive;

pub use crate::core::platform::services::is_valid_service_start_type;

/// Tabla única de verdad (patrón 4 de docs/BUGS.md): usada tanto por el motor para aplicar
/// como por `backup.rs` y `registry.rs` para validar cada clave, valor y tipo.
pub const REGISTRY_TWEAKS: &[RegistryTweakSpec] = &[
    RegistryTweakSpec {
        id: "game_dvr_enabled",
        label: "Desactivar grabación en segundo plano (GameDVR)",
        description: "Deshabilita AppCaptureEnabled en GameDVR para evitar sobrecarga de captura.",
        hive: RegHive::Hkcu,
        subkey: r"Software\Microsoft\Windows\CurrentVersion\GameDVR",
        value_name: "AppCaptureEnabled",
        value: RegTargetValue::Dword(0),
        min_tier: HardwareTier::LowEnd,
        applies_to_low_end: true,
        requires_relogon: false,
        in_profile: true,
    },
    RegistryTweakSpec {
        id: "game_config_store_fse",
        label: "Optimizar modo pantalla completa (GameConfigStore)",
        description: "Configura GameDVR_FSEBehaviorMode=2 para reducir latencia en juegos.",
        hive: RegHive::Hkcu,
        subkey: r"System\GameConfigStore",
        value_name: "GameDVR_FSEBehaviorMode",
        value: RegTargetValue::Dword(2),
        min_tier: HardwareTier::LowEnd,
        applies_to_low_end: true,
        requires_relogon: false,
        in_profile: true,
    },
    RegistryTweakSpec {
        id: "hw_gpu_scheduling",
        label: "Programación de GPU acelerada por hardware (HAGS)",
        description: "Activa HwSchMode=2 en el subsistema gráfico del kernel.",
        hive: RegHive::Hklm,
        subkey: r"SYSTEM\CurrentControlSet\Control\GraphicsDrivers",
        value_name: "HwSchMode",
        value: RegTargetValue::Dword(2),
        min_tier: HardwareTier::MidRange,
        applies_to_low_end: false,
        requires_relogon: true,
        in_profile: true,
    },
    RegistryTweakSpec {
        id: "mmcss_network_throttling",
        label: "Eliminar limitación de red multimedia (NetworkThrottlingIndex)",
        description: "Fija NetworkThrottlingIndex=0xFFFFFFFF en Multimedia\\SystemProfile.",
        hive: RegHive::Hklm,
        subkey: r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\Multimedia\SystemProfile",
        value_name: "NetworkThrottlingIndex",
        value: RegTargetValue::Dword(0xFFFF_FFFF),
        min_tier: HardwareTier::MidRange,
        applies_to_low_end: false,
        requires_relogon: true,
        in_profile: false,
    },
    RegistryTweakSpec {
        id: "mmcss_system_responsiveness",
        label: "Reservar menos CPU a tareas multimedia (SystemResponsiveness)",
        description: "Reduce SystemResponsiveness a 10%: deja libre para el resto una parte menor de la CPU que MMCSS reserva a tareas multimedia.",
        hive: RegHive::Hklm,
        subkey: r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\Multimedia\SystemProfile",
        value_name: "SystemResponsiveness",
        value: RegTargetValue::Dword(10),
        min_tier: HardwareTier::MidRange,
        applies_to_low_end: false,
        requires_relogon: true,
        in_profile: true,
    },
    RegistryTweakSpec {
        id: "mouse_no_acceleration",
        label: "Desactivar aceleración del puntero (curva lineal)",
        description: "Fija MouseSpeed=0, MouseThreshold1=0 y MouseThreshold2=0 (requiere reiniciar sesión).",
        hive: RegHive::Hkcu,
        subkey: r"Control Panel\Mouse",
        value_name: "MouseSpeed",
        value: RegTargetValue::Sz("0"),
        min_tier: HardwareTier::MidRange,
        applies_to_low_end: false,
        requires_relogon: true,
        in_profile: false,
    },
    RegistryTweakSpec {
        id: "mouse_threshold_1",
        label: "Umbral 1 de aceleración de ratón a cero",
        description: "Parte del perfil lineal de ratón en Control Panel\\Mouse.",
        hive: RegHive::Hkcu,
        subkey: r"Control Panel\Mouse",
        value_name: "MouseThreshold1",
        value: RegTargetValue::Sz("0"),
        min_tier: HardwareTier::MidRange,
        applies_to_low_end: false,
        requires_relogon: true,
        in_profile: false,
    },
    RegistryTweakSpec {
        id: "mouse_threshold_2",
        label: "Umbral 2 de aceleración de ratón a cero",
        description: "Parte del perfil lineal de ratón en Control Panel\\Mouse.",
        hive: RegHive::Hkcu,
        subkey: r"Control Panel\Mouse",
        value_name: "MouseThreshold2",
        value: RegTargetValue::Sz("0"),
        min_tier: HardwareTier::MidRange,
        applies_to_low_end: false,
        requires_relogon: true,
        in_profile: false,
    },
    RegistryTweakSpec {
        id: "telemetry_minimal",
        label: "Reducir nivel de telemetría diagnóstica",
        description: "Establece AllowTelemetry=1 (mínimo efectivo en ediciones Home/Pro; 0 solo aplica en Enterprise/Education).",
        hive: RegHive::Hklm,
        subkey: r"SOFTWARE\Policies\Microsoft\Windows\DataCollection",
        value_name: "AllowTelemetry",
        value: RegTargetValue::Dword(1),
        min_tier: HardwareTier::LowEnd,
        applies_to_low_end: true,
        requires_relogon: false,
        in_profile: true,
    },
    // --- OPT-IN INDIVIDUALES (in_profile: false) ---
    RegistryTweakSpec {
        id: "win11_classic_context_menu",
        label: "Menú contextual clásico de Windows 11",
        description: "Restaura el menú contextual completo al hacer clic derecho sin pulsar «Mostrar más opciones» (requiere reiniciar Explorador o sesión).",
        hive: RegHive::Hkcu,
        subkey: r"Software\Classes\CLSID\{86ca1aa0-34aa-4e8b-a509-50c905bae2a2}\InprocServer32",
        value_name: "",
        value: RegTargetValue::Sz(""),
        min_tier: HardwareTier::LowEnd,
        applies_to_low_end: true,
        requires_relogon: true,
        in_profile: false,
    },
    RegistryTweakSpec {
        id: "explorer_show_extensions",
        label: "Mostrar extensiones de archivos conocidas",
        description: "Fija HideFileExt=0 en el Explorador para ver siempre .exe, .mp4, .flac o .zip reales.",
        hive: RegHive::Hkcu,
        subkey: r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced",
        value_name: "HideFileExt",
        value: RegTargetValue::Dword(0),
        min_tier: HardwareTier::LowEnd,
        applies_to_low_end: true,
        requires_relogon: false,
        in_profile: false,
    },
    RegistryTweakSpec {
        id: "explorer_show_hidden",
        label: "Mostrar archivos y carpetas ocultos",
        description: "Fija Hidden=1 en el Explorador de Windows.",
        hive: RegHive::Hkcu,
        subkey: r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced",
        value_name: "Hidden",
        value: RegTargetValue::Dword(1),
        min_tier: HardwareTier::LowEnd,
        applies_to_low_end: true,
        requires_relogon: false,
        in_profile: false,
    },
    RegistryTweakSpec {
        id: "explorer_open_this_pc",
        label: "Abrir el Explorador en «Este equipo»",
        description: "Fija LaunchTo=1 para abrir directamente las unidades en lugar de Acceso rápido/Inicio.",
        hive: RegHive::Hkcu,
        subkey: r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced",
        value_name: "LaunchTo",
        value: RegTargetValue::Dword(1),
        min_tier: HardwareTier::LowEnd,
        applies_to_low_end: true,
        requires_relogon: false,
        in_profile: false,
    },
    RegistryTweakSpec {
        id: "taskbar_align_left",
        label: "Alinear barra de tareas a la izquierda (Windows 11)",
        description: "Fija TaskbarAl=0 en Explorer\\Advanced.",
        hive: RegHive::Hkcu,
        subkey: r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced",
        value_name: "TaskbarAl",
        value: RegTargetValue::Dword(0),
        min_tier: HardwareTier::LowEnd,
        applies_to_low_end: true,
        requires_relogon: false,
        in_profile: false,
    },
    RegistryTweakSpec {
        id: "taskbar_chat_off",
        label: "Ocultar botón de Chat en la barra de tareas",
        description: "Fija TaskbarMn=0 en Explorer\\Advanced.",
        hive: RegHive::Hkcu,
        subkey: r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced",
        value_name: "TaskbarMn",
        value: RegTargetValue::Dword(0),
        min_tier: HardwareTier::LowEnd,
        applies_to_low_end: true,
        requires_relogon: false,
        in_profile: false,
    },
    RegistryTweakSpec {
        id: "taskbar_animations_off",
        label: "Desactivar animaciones de la barra de tareas",
        description: "Fija TaskbarAnimations=0 para respuesta visual instantánea en equipos modestos.",
        hive: RegHive::Hkcu,
        subkey: r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced",
        value_name: "TaskbarAnimations",
        value: RegTargetValue::Dword(0),
        min_tier: HardwareTier::LowEnd,
        applies_to_low_end: true,
        requires_relogon: false,
        in_profile: false,
    },
    RegistryTweakSpec {
        id: "privacy_recall_off",
        label: "Desactivar Windows Recall / análisis AI",
        description: "Fija DisableAIDataAnalysis=1 mediante política local de WindowsAI.",
        hive: RegHive::Hklm,
        subkey: r"SOFTWARE\Policies\Microsoft\Windows\WindowsAI",
        value_name: "DisableAIDataAnalysis",
        value: RegTargetValue::Dword(1),
        min_tier: HardwareTier::LowEnd,
        applies_to_low_end: true,
        requires_relogon: false,
        in_profile: false,
    },
    RegistryTweakSpec {
        id: "start_recommendations_off",
        label: "Ocultar recomendaciones en el Menú Inicio",
        description: "Fija Start_IrisRecommendations=0 para evitar sugerencias patrocinadas en Inicio.",
        hive: RegHive::Hkcu,
        subkey: r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced",
        value_name: "Start_IrisRecommendations",
        value: RegTargetValue::Dword(0),
        min_tier: HardwareTier::LowEnd,
        applies_to_low_end: true,
        requires_relogon: false,
        in_profile: false,
    },
    RegistryTweakSpec {
        id: "wu_exclude_drivers",
        label: "Excluir drivers de Windows Update",
        description: "Fija ExcludeWUDriversInQualityUpdate=1 para que Windows Update no sobrescriba tus drivers.",
        hive: RegHive::Hklm,
        subkey: r"SOFTWARE\Policies\Microsoft\Windows\WindowsUpdate",
        value_name: "ExcludeWUDriversInQualityUpdate",
        value: RegTargetValue::Dword(1),
        min_tier: HardwareTier::LowEnd,
        applies_to_low_end: true,
        requires_relogon: false,
        in_profile: false,
    },
    RegistryTweakSpec {
        id: "ntfs_memory_usage",
        label: "Ampliar caché de tabla NTFS en RAM (NtfsMemoryUsage)",
        description: "Fija NtfsMemoryUsage=2 (equivalente a fsutil behavior set memoryusage 2) para acelerar accesos a disco.",
        hive: RegHive::Hklm,
        subkey: r"SYSTEM\CurrentControlSet\Control\FileSystem",
        value_name: "NtfsMemoryUsage",
        value: RegTargetValue::Dword(2),
        min_tier: HardwareTier::MidRange,
        applies_to_low_end: false,
        requires_relogon: true,
        in_profile: false,
    },
    RegistryTweakSpec {
        id: "ntfs_disable_8dot3",
        label: "Desactivar nombres cortos 8.3 heredados en NTFS",
        description: "Fija NtfsDisable8dot3NameCreation=1 para reducir escrituras de metadatos al crear archivos.",
        hive: RegHive::Hklm,
        subkey: r"SYSTEM\CurrentControlSet\Control\FileSystem",
        value_name: "NtfsDisable8dot3NameCreation",
        value: RegTargetValue::Dword(1),
        min_tier: HardwareTier::LowEnd,
        applies_to_low_end: true,
        requires_relogon: true,
        in_profile: false,
    },
    RegistryTweakSpec {
        id: "dns_negative_cache_off",
        label: "No cachear fallos temporales de DNS (NegativeCacheTime)",
        description: "Fija NegativeCacheTime=0 para evitar bloqueos de 5 minutos tras micro-cortes o cambios de DNS.",
        hive: RegHive::Hklm,
        subkey: r"SYSTEM\CurrentControlSet\Services\Dnscache\Parameters",
        value_name: "NegativeCacheTime",
        value: RegTargetValue::Dword(0),
        min_tier: HardwareTier::LowEnd,
        applies_to_low_end: true,
        requires_relogon: false,
        in_profile: false,
    },
    RegistryTweakSpec {
        id: "power_throttling_off",
        label: "Desactivar estrangulamiento energético EcoQoS (PowerThrottlingOff)",
        description: "Fija PowerThrottlingOff=1 para evitar caída de frecuencia en segundo plano (recomendado solo en escritorio).",
        hive: RegHive::Hklm,
        subkey: r"SYSTEM\CurrentControlSet\Control\Power\PowerThrottling",
        value_name: "PowerThrottlingOff",
        value: RegTargetValue::Dword(1),
        min_tier: HardwareTier::HighEnd,
        applies_to_low_end: false,
        requires_relogon: true,
        in_profile: false,
    },
    RegistryTweakSpec {
        id: "delivery_opt_lan",
        label: "Limitar Delivery Optimization a red local (LAN)",
        description: "Fija DODownloadMode=1 para evitar compartir parches de Windows Update por internet (P2P).",
        hive: RegHive::Hklm,
        subkey: r"SOFTWARE\Policies\Microsoft\Windows\DeliveryOptimization",
        value_name: "DODownloadMode",
        value: RegTargetValue::Dword(1),
        min_tier: HardwareTier::LowEnd,
        applies_to_low_end: true,
        requires_relogon: false,
        in_profile: false,
    },
];

pub const SERVICE_TWEAKS: &[ServiceTweakSpec] = &[
    ServiceTweakSpec {
        id: "svc_diagtrack",
        service_name: "DiagTrack",
        label: "Experiencias del usuario y telemetría conectadas",
        action: ServiceTargetAction::DisableAndStop,
        min_tier: HardwareTier::LowEnd,
        applies_to_low_end: true,
        in_profile: true,
    },
    ServiceTweakSpec {
        id: "svc_dmwappush",
        service_name: "dmwappushservice",
        label: "Servicio de enrutamiento de mensajes push WAP",
        action: ServiceTargetAction::DisableAndStop,
        min_tier: HardwareTier::LowEnd,
        applies_to_low_end: true,
        in_profile: false,
    },
    ServiceTweakSpec {
        id: "svc_sysmain",
        service_name: "SysMain",
        label: "Superfetch / SysMain (precarga en memoria)",
        action: ServiceTargetAction::DisableAndStop,
        min_tier: HardwareTier::MidRange,
        applies_to_low_end: false,
        in_profile: false,
    },
];

/// Ajustes de registro que entran en el perfil automático (los demás solo se validan al revertir).
pub fn profile_registry_tweaks() -> impl Iterator<Item = &'static RegistryTweakSpec> {
    REGISTRY_TWEAKS.iter().filter(|t| t.in_profile)
}

/// Ajustes de servicio que entran en el perfil automático.
pub fn profile_service_tweaks() -> impl Iterator<Item = &'static ServiceTweakSpec> {
    SERVICE_TWEAKS.iter().filter(|t| t.in_profile)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RegValueKind {
    Dword,
    Qword,
    Sz,
    ExpandSz,
    Binary,
}

impl RegValueKind {
    pub fn win32_type(self) -> u32 {
        match self {
            Self::Sz => 1,       // REG_SZ
            Self::ExpandSz => 2, // REG_EXPAND_SZ
            Self::Binary => 3,   // REG_BINARY
            Self::Dword => 4,    // REG_DWORD
            Self::Qword => 11,   // REG_QWORD
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RegTargetValue {
    Dword(u32),
    Sz(&'static str),
    Binary(&'static [u8]),
}

impl RegTargetValue {
    pub fn kind(&self) -> RegValueKind {
        match self {
            Self::Dword(_) => RegValueKind::Dword,
            Self::Sz(_) => RegValueKind::Sz,
            Self::Binary(_) => RegValueKind::Binary,
        }
    }

    pub fn to_bytes(&self) -> Vec<u8> {
        match self {
            Self::Dword(v) => v.to_le_bytes().to_vec(),
            Self::Sz(s) => s
                .encode_utf16()
                .chain(std::iter::once(0))
                .flat_map(|u| u.to_le_bytes())
                .collect(),
            Self::Binary(b) => b.to_vec(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct RegistryTweakSpec {
    pub id: &'static str,
    pub label: &'static str,
    pub description: &'static str,
    pub hive: RegHive,
    pub subkey: &'static str,
    pub value_name: &'static str,
    pub value: RegTargetValue,
    pub min_tier: HardwareTier,
    pub applies_to_low_end: bool,
    pub requires_relogon: bool,
    /// `false`: el ajuste no entra en el perfil automático (UX-02); sigue en la tabla para que un respaldo
    /// anterior que lo incluya se pueda validar y revertir.
    pub in_profile: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ServiceTargetAction {
    DisableAndStop,
    ManualStart,
}

#[derive(Debug, Clone)]
pub struct ServiceTweakSpec {
    pub id: &'static str,
    pub service_name: &'static str,
    pub label: &'static str,
    pub action: ServiceTargetAction,
    pub min_tier: HardwareTier,
    pub applies_to_low_end: bool,
    /// Igual que en `RegistryTweakSpec::in_profile`.
    pub in_profile: bool,
}

/// Comprueba si una entrada de registro del respaldo coincide exactamente con la tabla única.
pub fn is_allowed_registry_entry(hive: RegHive, subkey: &str, value_name: &str) -> bool {
    REGISTRY_TWEAKS.iter().any(|spec| {
        spec.hive == hive
            && spec.subkey.eq_ignore_ascii_case(subkey)
            && spec.value_name.eq_ignore_ascii_case(value_name)
    })
}

/// Comprueba si un nombre de servicio del respaldo pertenece a la tabla única.
pub fn is_allowed_service_name(service_name: &str) -> bool {
    SERVICE_TWEAKS
        .iter()
        .any(|spec| spec.service_name.eq_ignore_ascii_case(service_name))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// UX-02: lo que no tiene base documentada no entra en el perfil automático, pero un respaldo anterior que lo
    /// incluya se sigue pudiendo validar y revertir.
    #[test]
    fn ajustes_sin_base_fuera_del_perfil_pero_validos_al_revertir() {
        let fuera_reg = [
            "mmcss_network_throttling",
            "mouse_no_acceleration",
            "mouse_threshold_1",
            "mouse_threshold_2",
            "win11_classic_context_menu",
            "explorer_show_extensions",
            "wu_exclude_drivers",
        ];
        for id in fuera_reg {
            assert!(!profile_registry_tweaks().any(|t| t.id == id), "{id}");
            assert!(REGISTRY_TWEAKS.iter().any(|t| t.id == id), "{id}");
        }
        for id in ["svc_dmwappush", "svc_sysmain"] {
            assert!(!profile_service_tweaks().any(|t| t.id == id), "{id}");
        }
        assert!(is_allowed_registry_entry(
            RegHive::Hklm,
            r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\Multimedia\SystemProfile",
            "NetworkThrottlingIndex"
        ));
        assert!(is_allowed_service_name("SysMain"));
    }
}
