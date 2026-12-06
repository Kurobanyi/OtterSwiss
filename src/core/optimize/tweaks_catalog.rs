use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::core::hardware::profile::HardwareTier;

pub use crate::core::platform::registry::RegHive;
pub use crate::core::platform::services::is_valid_service_start_type;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TweakCategory {
    Privacy,
    Explorer,
    Keyboard,
    Power,
    WindowsUpdate,
    Security,
    Services,
    TelemetryTasks,
    Performance,
}

impl TweakCategory {
    pub const OPT_IN_ORDER: [Self; 8] = [
        Self::Privacy,
        Self::Explorer,
        Self::Keyboard,
        Self::Power,
        Self::WindowsUpdate,
        Self::Security,
        Self::Services,
        Self::TelemetryTasks,
    ];

    #[must_use]
    pub const fn label_es(self) -> &'static str {
        match self {
            Self::Privacy => "Privacidad y sugerencias",
            Self::Explorer => "Explorador y shell",
            Self::Keyboard => "Teclado y respuesta",
            Self::Power => "Energía e inicio",
            Self::WindowsUpdate => "Windows Update",
            Self::Security => "Endurecimiento de seguridad",
            Self::Services => "Servicios opcionales",
            Self::TelemetryTasks => "Tareas programadas de telemetría",
            Self::Performance => "Rendimiento",
        }
    }
}

/// Tabla única de verdad (patrón 4 de docs/BUGS.md): usada tanto por el motor para aplicar
/// como por `backup.rs` y `registry.rs` para validar cada clave, valor y tipo.
pub const REGISTRY_TWEAKS: &[RegistryTweakSpec] = &[
    // --- Ajustes de perfil automático / legado ---
    RegistryTweakSpec {
        id: "game_dvr_enabled",
        label: "Desactivar grabación en segundo plano (GameDVR)",
        description: "Deshabilita AppCaptureEnabled en GameDVR para evitar sobrecarga de captura.",
        category: TweakCategory::Performance,
        hive: RegHive::Hkcu,
        subkey: r"Software\Microsoft\Windows\CurrentVersion\GameDVR",
        value_name: "AppCaptureEnabled",
        value: RegTargetValue::Dword(0),
        min_tier: HardwareTier::LowEnd,
        applies_to_low_end: true,
        requires_relogon: false,
        in_profile: true,
        source: "https://learn.microsoft.com/en-us/windows/client-management/mdm/policy-csp-admx-gamedvr",
    },
    RegistryTweakSpec {
        id: "game_config_store_fse",
        label: "Optimizar modo pantalla completa (GameConfigStore)",
        description: "Configura GameDVR_FSEBehaviorMode=2 para reducir latencia en juegos.",
        category: TweakCategory::Performance,
        hive: RegHive::Hkcu,
        subkey: r"System\GameConfigStore",
        value_name: "GameDVR_FSEBehaviorMode",
        value: RegTargetValue::Dword(2),
        min_tier: HardwareTier::LowEnd,
        applies_to_low_end: true,
        requires_relogon: false,
        in_profile: true,
        source: "https://learn.microsoft.com/en-us/answers/questions/5538527/why-is-there-a-delay-when-clicking-the-power",
    },
    RegistryTweakSpec {
        id: "hw_gpu_scheduling",
        label: "Programación de GPU acelerada por hardware (HAGS)",
        description: "Activa HwSchMode=2 en el subsistema gráfico del kernel.",
        category: TweakCategory::Performance,
        hive: RegHive::Hklm,
        subkey: r"SYSTEM\CurrentControlSet\Control\GraphicsDrivers",
        value_name: "HwSchMode",
        value: RegTargetValue::Dword(2),
        min_tier: HardwareTier::MidRange,
        applies_to_low_end: false,
        requires_relogon: true,
        in_profile: true,
        source: "https://learn.microsoft.com/en-us/windows-hardware/drivers/display/hardware-accelerated-gpu-scheduling",
    },
    RegistryTweakSpec {
        id: "mmcss_network_throttling",
        label: "Eliminar limitación de red multimedia (NetworkThrottlingIndex)",
        description: "Fija NetworkThrottlingIndex=0xFFFFFFFF en Multimedia\\SystemProfile.",
        category: TweakCategory::Performance,
        hive: RegHive::Hklm,
        subkey: r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\Multimedia\SystemProfile",
        value_name: "NetworkThrottlingIndex",
        value: RegTargetValue::Dword(0xFFFF_FFFF),
        min_tier: HardwareTier::MidRange,
        applies_to_low_end: false,
        requires_relogon: true,
        in_profile: false,
        source: "https://learn.microsoft.com/en-us/windows/win32/procthread/multimedia-class-scheduler-service",
    },
    RegistryTweakSpec {
        id: "mmcss_system_responsiveness",
        label: "Reservar menos CPU a tareas multimedia (SystemResponsiveness)",
        description: "Reduce SystemResponsiveness a 10%: deja libre para el resto una parte menor de la CPU que MMCSS reserva a tareas multimedia.",
        category: TweakCategory::Performance,
        hive: RegHive::Hklm,
        subkey: r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\Multimedia\SystemProfile",
        value_name: "SystemResponsiveness",
        value: RegTargetValue::Dword(10),
        min_tier: HardwareTier::MidRange,
        applies_to_low_end: false,
        requires_relogon: true,
        in_profile: true,
        source: "https://learn.microsoft.com/en-us/windows/win32/procthread/multimedia-class-scheduler-service",
    },
    RegistryTweakSpec {
        id: "mouse_no_acceleration",
        label: "Desactivar aceleración del puntero (curva lineal)",
        description: "Fija MouseSpeed=0, MouseThreshold1=0 y MouseThreshold2=0 (requiere reiniciar sesión).",
        category: TweakCategory::Keyboard,
        hive: RegHive::Hkcu,
        subkey: r"Control Panel\Mouse",
        value_name: "MouseSpeed",
        value: RegTargetValue::Sz("0"),
        min_tier: HardwareTier::MidRange,
        applies_to_low_end: false,
        requires_relogon: true,
        in_profile: false,
        source: "https://learn.microsoft.com/en-us/windows-hardware/drivers/hid/mouse-pointer-ballistics",
    },
    RegistryTweakSpec {
        id: "mouse_threshold_1",
        label: "Umbral 1 de aceleración de ratón a cero",
        description: "Parte del perfil lineal de ratón en Control Panel\\Mouse.",
        category: TweakCategory::Keyboard,
        hive: RegHive::Hkcu,
        subkey: r"Control Panel\Mouse",
        value_name: "MouseThreshold1",
        value: RegTargetValue::Sz("0"),
        min_tier: HardwareTier::MidRange,
        applies_to_low_end: false,
        requires_relogon: true,
        in_profile: false,
        source: "https://learn.microsoft.com/en-us/windows-hardware/drivers/hid/mouse-pointer-ballistics",
    },
    RegistryTweakSpec {
        id: "mouse_threshold_2",
        label: "Umbral 2 de aceleración de ratón a cero",
        description: "Parte del perfil lineal de ratón en Control Panel\\Mouse.",
        category: TweakCategory::Keyboard,
        hive: RegHive::Hkcu,
        subkey: r"Control Panel\Mouse",
        value_name: "MouseThreshold2",
        value: RegTargetValue::Sz("0"),
        min_tier: HardwareTier::MidRange,
        applies_to_low_end: false,
        requires_relogon: true,
        in_profile: false,
        source: "https://learn.microsoft.com/en-us/windows-hardware/drivers/hid/mouse-pointer-ballistics",
    },
    RegistryTweakSpec {
        id: "telemetry_minimal",
        label: "Reducir nivel de telemetría diagnóstica",
        description: "Establece AllowTelemetry=1 (mínimo efectivo en ediciones Home/Pro; 0 solo aplica en Enterprise/Education).",
        category: TweakCategory::Performance,
        hive: RegHive::Hklm,
        subkey: r"SOFTWARE\Policies\Microsoft\Windows\DataCollection",
        value_name: "AllowTelemetry",
        value: RegTargetValue::Dword(1),
        min_tier: HardwareTier::LowEnd,
        applies_to_low_end: true,
        requires_relogon: false,
        in_profile: true,
        source: "https://learn.microsoft.com/en-us/windows/privacy/configure-windows-diagnostic-data-in-your-organization",
    },
    // --- OPT-IN: Explorador (in_profile: false) ---
    RegistryTweakSpec {
        id: "win11_classic_context_menu",
        label: "Menú contextual clásico de Windows 11",
        description: "Restaura el menú contextual completo al hacer clic derecho sin pulsar «Mostrar más opciones» (requiere reiniciar Explorador o sesión).",
        category: TweakCategory::Explorer,
        hive: RegHive::Hkcu,
        subkey: r"Software\Classes\CLSID\{86ca1aa0-34aa-4e8b-a509-50c905bae2a2}\InprocServer32",
        value_name: "",
        value: RegTargetValue::Sz(""),
        min_tier: HardwareTier::LowEnd,
        applies_to_low_end: true,
        requires_relogon: true,
        in_profile: false,
        source: "https://learn.microsoft.com/en-us/answers/questions/2287432/how-to-enable-classic-context-menu-in-windows-11",
    },
    RegistryTweakSpec {
        id: "explorer_show_extensions",
        label: "Mostrar extensiones de archivos conocidas",
        description: "Fija HideFileExt=0 en el Explorador para ver siempre .exe, .mp4, .flac o .zip reales.",
        category: TweakCategory::Explorer,
        hive: RegHive::Hkcu,
        subkey: r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced",
        value_name: "HideFileExt",
        value: RegTargetValue::Dword(0),
        min_tier: HardwareTier::LowEnd,
        applies_to_low_end: true,
        requires_relogon: false,
        in_profile: false,
        source: "https://learn.microsoft.com/en-us/openspecs/windows_protocols/ms-gppref/2c88e06c-c352-49e2-9927-460506aa38c2",
    },
    RegistryTweakSpec {
        id: "explorer_show_hidden",
        label: "Mostrar archivos y carpetas ocultos",
        description: "Fija Hidden=1 en el Explorador de Windows.",
        category: TweakCategory::Explorer,
        hive: RegHive::Hkcu,
        subkey: r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced",
        value_name: "Hidden",
        value: RegTargetValue::Dword(1),
        min_tier: HardwareTier::LowEnd,
        applies_to_low_end: true,
        requires_relogon: false,
        in_profile: false,
        source: "https://learn.microsoft.com/en-us/openspecs/windows_protocols/ms-gppref/2c88e06c-c352-49e2-9927-460506aa38c2",
    },
    RegistryTweakSpec {
        id: "explorer_open_this_pc",
        label: "Abrir el Explorador en «Este equipo»",
        description: "Fija LaunchTo=1 para abrir directamente las unidades en lugar de Acceso rápido/Inicio.",
        category: TweakCategory::Explorer,
        hive: RegHive::Hkcu,
        subkey: r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced",
        value_name: "LaunchTo",
        value: RegTargetValue::Dword(1),
        min_tier: HardwareTier::LowEnd,
        applies_to_low_end: true,
        requires_relogon: false,
        in_profile: false,
        source: "https://learn.microsoft.com/en-us/answers/questions/1164151/how-to-disable-recent-files-in-quick-access-using",
    },
    RegistryTweakSpec {
        id: "explorer_full_path_title",
        label: "Ruta completa en la barra de título del Explorador",
        description: "Fija CabinetState\\FullPath=1 para ver la ruta completa de carpeta en la barra de título.",
        category: TweakCategory::Explorer,
        hive: RegHive::Hkcu,
        subkey: r"Software\Microsoft\Windows\CurrentVersion\Explorer\CabinetState",
        value_name: "FullPath",
        value: RegTargetValue::Dword(1),
        min_tier: HardwareTier::LowEnd,
        applies_to_low_end: true,
        requires_relogon: false,
        in_profile: false,
        source: "https://learn.microsoft.com/en-us/openspecs/windows_protocols/ms-gppref/2c88e06c-c352-49e2-9927-460506aa38c2",
    },
    RegistryTweakSpec {
        id: "explorer_hide_recent",
        label: "Ocultar archivos recientes en Acceso rápido",
        description: "Fija ShowRecent=0 para no mostrar archivos usados recientemente en Inicio/Acceso rápido.",
        category: TweakCategory::Explorer,
        hive: RegHive::Hkcu,
        subkey: r"Software\Microsoft\Windows\CurrentVersion\Explorer",
        value_name: "ShowRecent",
        value: RegTargetValue::Dword(0),
        min_tier: HardwareTier::LowEnd,
        applies_to_low_end: true,
        requires_relogon: false,
        in_profile: false,
        source: "https://learn.microsoft.com/en-us/answers/questions/1164151/how-to-disable-recent-files-in-quick-access-using",
    },
    RegistryTweakSpec {
        id: "explorer_hide_frequent",
        label: "Ocultar carpetas frecuentes en Acceso rápido",
        description: "Fija ShowFrequent=0 para no mostrar carpetas frecuentes en Inicio/Acceso rápido.",
        category: TweakCategory::Explorer,
        hive: RegHive::Hkcu,
        subkey: r"Software\Microsoft\Windows\CurrentVersion\Explorer",
        value_name: "ShowFrequent",
        value: RegTargetValue::Dword(0),
        min_tier: HardwareTier::LowEnd,
        applies_to_low_end: true,
        requires_relogon: false,
        in_profile: false,
        source: "https://learn.microsoft.com/en-us/answers/questions/1164151/how-to-disable-recent-files-in-quick-access-using",
    },
    RegistryTweakSpec {
        id: "taskbar_align_left",
        label: "Alinear barra de tareas a la izquierda (Windows 11)",
        description: "Fija TaskbarAl=0 en Explorer\\Advanced.",
        category: TweakCategory::Explorer,
        hive: RegHive::Hkcu,
        subkey: r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced",
        value_name: "TaskbarAl",
        value: RegTargetValue::Dword(0),
        min_tier: HardwareTier::LowEnd,
        applies_to_low_end: true,
        requires_relogon: false,
        in_profile: false,
        source: "https://learn.microsoft.com/en-us/answers/questions/1344792/windows-11-taskbar-alignment-registry",
    },
    RegistryTweakSpec {
        id: "taskbar_chat_off",
        label: "Ocultar botón de Chat en la barra de tareas",
        description: "Fija TaskbarMn=0 en Explorer\\Advanced.",
        category: TweakCategory::Explorer,
        hive: RegHive::Hkcu,
        subkey: r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced",
        value_name: "TaskbarMn",
        value: RegTargetValue::Dword(0),
        min_tier: HardwareTier::LowEnd,
        applies_to_low_end: true,
        requires_relogon: false,
        in_profile: false,
        source: "https://learn.microsoft.com/en-us/windows/client-management/mdm/policy-csp-experience",
    },
    RegistryTweakSpec {
        id: "taskbar_animations_off",
        label: "Desactivar animaciones de la barra de tareas",
        description: "Fija TaskbarAnimations=0 para respuesta visual instantánea en equipos modestos.",
        category: TweakCategory::Explorer,
        hive: RegHive::Hkcu,
        subkey: r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced",
        value_name: "TaskbarAnimations",
        value: RegTargetValue::Dword(0),
        min_tier: HardwareTier::LowEnd,
        applies_to_low_end: true,
        requires_relogon: false,
        in_profile: false,
        source: "https://learn.microsoft.com/en-us/windows-server/remote/remote-desktop-services/rds-vdi-optimization",
    },
    RegistryTweakSpec {
        id: "start_recommendations_off",
        label: "Ocultar recomendaciones en el Menú Inicio",
        description: "Fija Start_IrisRecommendations=0 para evitar sugerencias patrocinadas en Inicio.",
        category: TweakCategory::Explorer,
        hive: RegHive::Hkcu,
        subkey: r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced",
        value_name: "Start_IrisRecommendations",
        value: RegTargetValue::Dword(0),
        min_tier: HardwareTier::LowEnd,
        applies_to_low_end: true,
        requires_relogon: false,
        in_profile: false,
        source: "https://learn.microsoft.com/en-us/windows/configuration/start/layout",
    },
    // --- OPT-IN: Privacidad (in_profile: false) ---
    RegistryTweakSpec {
        id: "privacy_recall_off",
        label: "Desactivar Windows Recall / análisis AI",
        description: "Fija DisableAIDataAnalysis=1 mediante política local de WindowsAI.",
        category: TweakCategory::Privacy,
        hive: RegHive::Hklm,
        subkey: r"SOFTWARE\Policies\Microsoft\Windows\WindowsAI",
        value_name: "DisableAIDataAnalysis",
        value: RegTargetValue::Dword(1),
        min_tier: HardwareTier::LowEnd,
        applies_to_low_end: true,
        requires_relogon: false,
        in_profile: false,
        source: "https://learn.microsoft.com/en-us/windows/client-management/manage-recall",
    },
    RegistryTweakSpec {
        id: "privacy_advertising_id",
        label: "Desactivar ID de publicidad",
        description: "Fija AdvertisingInfo\\Enabled=0 para impedir publicidad personalizada por ID de usuario.",
        category: TweakCategory::Privacy,
        hive: RegHive::Hkcu,
        subkey: r"Software\Microsoft\Windows\CurrentVersion\AdvertisingInfo",
        value_name: "Enabled",
        value: RegTargetValue::Dword(0),
        min_tier: HardwareTier::LowEnd,
        applies_to_low_end: true,
        requires_relogon: false,
        in_profile: false,
        source: "https://learn.microsoft.com/en-us/windows/privacy/manage-connections-from-windows-operating-system-components-to-microsoft-services",
    },
    RegistryTweakSpec {
        id: "privacy_tailored_experiences",
        label: "Desactivar experiencias personalizadas",
        description: "Fija TailoredExperiencesWithDiagnosticDataEnabled=0 para no usar telemetría en sugerencias.",
        category: TweakCategory::Privacy,
        hive: RegHive::Hkcu,
        subkey: r"Software\Microsoft\Windows\CurrentVersion\Privacy",
        value_name: "TailoredExperiencesWithDiagnosticDataEnabled",
        value: RegTargetValue::Dword(0),
        min_tier: HardwareTier::LowEnd,
        applies_to_low_end: true,
        requires_relogon: false,
        in_profile: false,
        source: "https://learn.microsoft.com/en-us/windows/privacy/manage-connections-from-windows-operating-system-components-to-microsoft-services",
    },
    RegistryTweakSpec {
        id: "privacy_activity_feed",
        label: "Desactivar Historial de actividad (EnableActivityFeed=0)",
        description: "Política oficial que desactiva la recopilación local de historial de actividades.",
        category: TweakCategory::Privacy,
        hive: RegHive::Hklm,
        subkey: r"SOFTWARE\Policies\Microsoft\Windows\System",
        value_name: "EnableActivityFeed",
        value: RegTargetValue::Dword(0),
        min_tier: HardwareTier::LowEnd,
        applies_to_low_end: true,
        requires_relogon: false,
        in_profile: false,
        source: "https://learn.microsoft.com/en-us/windows/privacy/manage-connections-from-windows-operating-system-components-to-microsoft-services",
    },
    RegistryTweakSpec {
        id: "privacy_publish_activities",
        label: "Desactivar publicación de actividades (PublishUserActivities=0)",
        description: "Política oficial que impide publicar actividades del usuario entre dispositivos.",
        category: TweakCategory::Privacy,
        hive: RegHive::Hklm,
        subkey: r"SOFTWARE\Policies\Microsoft\Windows\System",
        value_name: "PublishUserActivities",
        value: RegTargetValue::Dword(0),
        min_tier: HardwareTier::LowEnd,
        applies_to_low_end: true,
        requires_relogon: false,
        in_profile: false,
        source: "https://learn.microsoft.com/en-us/windows/privacy/manage-connections-from-windows-operating-system-components-to-microsoft-services",
    },
    RegistryTweakSpec {
        id: "privacy_upload_activities",
        label: "Desactivar subida de actividades a la nube (UploadUserActivities=0)",
        description: "Política oficial que impide enviar el historial de actividad a servidores de Microsoft.",
        category: TweakCategory::Privacy,
        hive: RegHive::Hklm,
        subkey: r"SOFTWARE\Policies\Microsoft\Windows\System",
        value_name: "UploadUserActivities",
        value: RegTargetValue::Dword(0),
        min_tier: HardwareTier::LowEnd,
        applies_to_low_end: true,
        requires_relogon: false,
        in_profile: false,
        source: "https://learn.microsoft.com/en-us/windows/privacy/manage-connections-from-windows-operating-system-components-to-microsoft-services",
    },
    RegistryTweakSpec {
        id: "privacy_bing_search",
        label: "Desactivar búsqueda web de Bing en Inicio",
        description: "Fija BingSearchEnabled=0 para limitar la búsqueda del menú Inicio al equipo local.",
        category: TweakCategory::Privacy,
        hive: RegHive::Hkcu,
        subkey: r"Software\Microsoft\Windows\CurrentVersion\Search",
        value_name: "BingSearchEnabled",
        value: RegTargetValue::Dword(0),
        min_tier: HardwareTier::LowEnd,
        applies_to_low_end: true,
        requires_relogon: true,
        in_profile: false,
        source: "https://learn.microsoft.com/en-us/answers/questions/5538527/why-is-there-a-delay-when-clicking-the-power",
    },
    RegistryTweakSpec {
        id: "privacy_search_suggestions",
        label: "Desactivar sugerencias web en el cuadro de búsqueda",
        description: "Fija DisableSearchBoxSuggestions=1 para ocultar sugerencias en línea en Inicio/Explorador.",
        category: TweakCategory::Privacy,
        hive: RegHive::Hkcu,
        subkey: r"Software\Policies\Microsoft\Windows\Explorer",
        value_name: "DisableSearchBoxSuggestions",
        value: RegTargetValue::Dword(1),
        min_tier: HardwareTier::LowEnd,
        applies_to_low_end: true,
        requires_relogon: true,
        in_profile: false,
        source: "https://learn.microsoft.com/en-us/windows/client-management/mdm/policy-csp-search",
    },
    RegistryTweakSpec {
        id: "privacy_cdm_start",
        label: "Ocultar sugerencias de apps en Inicio (338388)",
        description: "Desactiva contenido sugerido ocasional en Inicio (SubscribedContent-338388Enabled=0).",
        category: TweakCategory::Privacy,
        hive: RegHive::Hkcu,
        subkey: r"Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager",
        value_name: "SubscribedContent-338388Enabled",
        value: RegTargetValue::Dword(0),
        min_tier: HardwareTier::LowEnd,
        applies_to_low_end: true,
        requires_relogon: false,
        in_profile: false,
        source: "https://learn.microsoft.com/en-us/windows-server/remote/remote-desktop-services/rds-vdi-optimization",
    },
    RegistryTweakSpec {
        id: "privacy_cdm_tips",
        label: "Ocultar consejos y trucos de Windows (338389)",
        description: "Desactiva consejos en Spotlight y sugerencias (SubscribedContent-338389Enabled=0).",
        category: TweakCategory::Privacy,
        hive: RegHive::Hkcu,
        subkey: r"Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager",
        value_name: "SubscribedContent-338389Enabled",
        value: RegTargetValue::Dword(0),
        min_tier: HardwareTier::LowEnd,
        applies_to_low_end: true,
        requires_relogon: false,
        in_profile: false,
        source: "https://learn.microsoft.com/en-us/windows-server/remote/remote-desktop-services/rds-vdi-optimization",
    },
    RegistryTweakSpec {
        id: "privacy_cdm_settings_1",
        label: "Ocultar contenido sugerido en Configuración A (353694)",
        description: "Desactiva tarjetas sugeridas en Configuración (SubscribedContent-353694Enabled=0).",
        category: TweakCategory::Privacy,
        hive: RegHive::Hkcu,
        subkey: r"Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager",
        value_name: "SubscribedContent-353694Enabled",
        value: RegTargetValue::Dword(0),
        min_tier: HardwareTier::LowEnd,
        applies_to_low_end: true,
        requires_relogon: false,
        in_profile: false,
        source: "https://learn.microsoft.com/en-us/windows-server/remote/remote-desktop-services/rds-vdi-optimization",
    },
    RegistryTweakSpec {
        id: "privacy_cdm_settings_2",
        label: "Ocultar contenido sugerido en Configuración B (353696)",
        description: "Desactiva recomendaciones de servicios en Configuración (SubscribedContent-353696Enabled=0).",
        category: TweakCategory::Privacy,
        hive: RegHive::Hkcu,
        subkey: r"Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager",
        value_name: "SubscribedContent-353696Enabled",
        value: RegTargetValue::Dword(0),
        min_tier: HardwareTier::LowEnd,
        applies_to_low_end: true,
        requires_relogon: false,
        in_profile: false,
        source: "https://learn.microsoft.com/en-us/windows-server/remote/remote-desktop-services/rds-vdi-optimization",
    },
    RegistryTweakSpec {
        id: "privacy_cdm_system_pane",
        label: "Desactivar sugerencias del panel del sistema",
        description: "Fija SystemPaneSuggestionsEnabled=0 en ContentDeliveryManager.",
        category: TweakCategory::Privacy,
        hive: RegHive::Hkcu,
        subkey: r"Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager",
        value_name: "SystemPaneSuggestionsEnabled",
        value: RegTargetValue::Dword(0),
        min_tier: HardwareTier::LowEnd,
        applies_to_low_end: true,
        requires_relogon: false,
        in_profile: false,
        source: "https://learn.microsoft.com/en-us/windows-server/remote/remote-desktop-services/rds-vdi-optimization",
    },
    RegistryTweakSpec {
        id: "privacy_feedback_siuf",
        label: "Frecuencia de comentarios de Windows en Nunca",
        description: "Fija NumberOfSIUFInPeriod=0 para desactivar encuestas emergentes de opiniones.",
        category: TweakCategory::Privacy,
        hive: RegHive::Hkcu,
        subkey: r"Software\Microsoft\Siuf\Rules",
        value_name: "NumberOfSIUFInPeriod",
        value: RegTargetValue::Dword(0),
        min_tier: HardwareTier::LowEnd,
        applies_to_low_end: true,
        requires_relogon: false,
        in_profile: false,
        source: "https://learn.microsoft.com/en-us/windows/privacy/manage-connections-from-windows-operating-system-components-to-microsoft-services",
    },
    RegistryTweakSpec {
        id: "delivery_opt_lan",
        label: "Limitar Delivery Optimization a red local (LAN)",
        description: "Fija DODownloadMode=1 para evitar compartir parches de Windows Update por internet (P2P).",
        category: TweakCategory::Privacy,
        hive: RegHive::Hklm,
        subkey: r"SOFTWARE\Policies\Microsoft\Windows\DeliveryOptimization",
        value_name: "DODownloadMode",
        value: RegTargetValue::Dword(1),
        min_tier: HardwareTier::LowEnd,
        applies_to_low_end: true,
        requires_relogon: false,
        in_profile: false,
        source: "https://learn.microsoft.com/en-us/windows/deployment/do/waas-delivery-optimization-reference",
    },
    // --- OPT-IN: Teclado y respuesta (REG_SZ, in_profile: false) ---
    RegistryTweakSpec {
        id: "kbd_sticky_keys",
        label: "Desactivar aviso de Teclas Especiales (StickyKeys)",
        description: "Evita el aviso al pulsar Shift cinco veces fijando Flags=506.",
        category: TweakCategory::Keyboard,
        hive: RegHive::Hkcu,
        subkey: r"Control Panel\Accessibility\StickyKeys",
        value_name: "Flags",
        value: RegTargetValue::Sz("506"),
        min_tier: HardwareTier::LowEnd,
        applies_to_low_end: true,
        requires_relogon: false,
        in_profile: false,
        source: "https://learn.microsoft.com/en-us/answers/questions/386614/how-to-disable-sticky-keys-shortcut-via-registry",
    },
    RegistryTweakSpec {
        id: "kbd_filter_keys",
        label: "Desactivar aviso de Teclas de Filtro (Keyboard Response)",
        description: "Evita el aviso al mantener Shift derecho 8 segundos fijando Flags=122.",
        category: TweakCategory::Keyboard,
        hive: RegHive::Hkcu,
        subkey: r"Control Panel\Accessibility\Keyboard Response",
        value_name: "Flags",
        value: RegTargetValue::Sz("122"),
        min_tier: HardwareTier::LowEnd,
        applies_to_low_end: true,
        requires_relogon: false,
        in_profile: false,
        source: "https://learn.microsoft.com/en-us/answers/questions/386614/how-to-disable-sticky-keys-shortcut-via-registry",
    },
    RegistryTweakSpec {
        id: "kbd_toggle_keys",
        label: "Desactivar aviso de Teclas de Alternancia (ToggleKeys)",
        description: "Evita el sonido/diálogo al mantener Bloq Mayús 5 segundos fijando Flags=58.",
        category: TweakCategory::Keyboard,
        hive: RegHive::Hkcu,
        subkey: r"Control Panel\Accessibility\ToggleKeys",
        value_name: "Flags",
        value: RegTargetValue::Sz("58"),
        min_tier: HardwareTier::LowEnd,
        applies_to_low_end: true,
        requires_relogon: false,
        in_profile: false,
        source: "https://learn.microsoft.com/en-us/answers/questions/386614/how-to-disable-sticky-keys-shortcut-via-registry",
    },
    RegistryTweakSpec {
        id: "kbd_menu_show_delay",
        label: "Eliminar retardo de submenús (MenuShowDelay=0)",
        description: "Reduce a 0 ms el retardo al pasar el cursor sobre submenús clásicos (por defecto: 400).",
        category: TweakCategory::Keyboard,
        hive: RegHive::Hkcu,
        subkey: r"Control Panel\Desktop",
        value_name: "MenuShowDelay",
        value: RegTargetValue::Sz("0"),
        min_tier: HardwareTier::LowEnd,
        applies_to_low_end: true,
        requires_relogon: true,
        in_profile: false,
        source: "https://learn.microsoft.com/en-us/answers/questions/1605650/my-high-end-laptop-stutter-in-windows-11-animation",
    },
    // --- OPT-IN: Energía y sistema (in_profile: false) ---
    RegistryTweakSpec {
        id: "power_fast_startup_off",
        label: "Desactivar Inicio rápido (HiberbootEnabled=0)",
        description: "Hace que Apagar realice un cierre limpio completo, evitando fallos de drivers y actualizaciones.",
        category: TweakCategory::Power,
        hive: RegHive::Hklm,
        subkey: r"SYSTEM\CurrentControlSet\Control\Session Manager\Power",
        value_name: "HiberbootEnabled",
        value: RegTargetValue::Dword(0),
        min_tier: HardwareTier::LowEnd,
        applies_to_low_end: true,
        requires_relogon: false,
        in_profile: false,
        source: "https://learn.microsoft.com/en-us/troubleshoot/windows-client/deployment/updates-not-install-with-fast-startup",
    },
    RegistryTweakSpec {
        id: "ntfs_memory_usage",
        label: "Ampliar caché de tabla NTFS en RAM (NtfsMemoryUsage)",
        description: "Fija NtfsMemoryUsage=2 (equivalente a fsutil behavior set memoryusage 2) para acelerar accesos a disco.",
        category: TweakCategory::Power,
        hive: RegHive::Hklm,
        subkey: r"SYSTEM\CurrentControlSet\Control\FileSystem",
        value_name: "NtfsMemoryUsage",
        value: RegTargetValue::Dword(2),
        min_tier: HardwareTier::MidRange,
        applies_to_low_end: false,
        requires_relogon: true,
        in_profile: false,
        source: "https://learn.microsoft.com/en-us/windows-server/administration/windows-commands/fsutil-behavior",
    },
    RegistryTweakSpec {
        id: "ntfs_disable_8dot3",
        label: "Desactivar nombres cortos 8.3 heredados en NTFS",
        description: "Fija NtfsDisable8dot3NameCreation=1 para reducir escrituras de metadatos al crear archivos.",
        category: TweakCategory::Power,
        hive: RegHive::Hklm,
        subkey: r"SYSTEM\CurrentControlSet\Control\FileSystem",
        value_name: "NtfsDisable8dot3NameCreation",
        value: RegTargetValue::Dword(1),
        min_tier: HardwareTier::LowEnd,
        applies_to_low_end: true,
        requires_relogon: true,
        in_profile: false,
        source: "https://learn.microsoft.com/en-us/windows-server/administration/windows-commands/fsutil-behavior",
    },
    RegistryTweakSpec {
        id: "dns_negative_cache_off",
        label: "No cachear fallos temporales de DNS (NegativeCacheTime)",
        description: "Fija NegativeCacheTime=0 para evitar bloqueos de 5 minutos tras micro-cortes o cambios de DNS.",
        category: TweakCategory::Power,
        hive: RegHive::Hklm,
        subkey: r"SYSTEM\CurrentControlSet\Services\Dnscache\Parameters",
        value_name: "NegativeCacheTime",
        value: RegTargetValue::Dword(0),
        min_tier: HardwareTier::LowEnd,
        applies_to_low_end: true,
        requires_relogon: false,
        in_profile: false,
        source: "https://learn.microsoft.com/en-us/troubleshoot/windows-server/networking/configure-dns-client-caching",
    },
    RegistryTweakSpec {
        id: "power_throttling_off",
        label: "Desactivar estrangulamiento energético EcoQoS (PowerThrottlingOff)",
        description: "Fija PowerThrottlingOff=1 para evitar caída de frecuencia en segundo plano (recomendado solo en escritorio).",
        category: TweakCategory::Power,
        hive: RegHive::Hklm,
        subkey: r"SYSTEM\CurrentControlSet\Control\Power\PowerThrottling",
        value_name: "PowerThrottlingOff",
        value: RegTargetValue::Dword(1),
        min_tier: HardwareTier::HighEnd,
        applies_to_low_end: false,
        requires_relogon: true,
        in_profile: false,
        source: "https://learn.microsoft.com/en-us/windows-hardware/drivers/battery/power-throttling",
    },
    // --- OPT-IN: Windows Update (in_profile: false) ---
    RegistryTweakSpec {
        id: "wu_exclude_drivers",
        label: "Excluir drivers de Windows Update",
        description: "Fija ExcludeWUDriversInQualityUpdate=1 para que Windows Update no sobrescriba tus drivers.",
        category: TweakCategory::WindowsUpdate,
        hive: RegHive::Hklm,
        subkey: r"SOFTWARE\Policies\Microsoft\Windows\WindowsUpdate",
        value_name: "ExcludeWUDriversInQualityUpdate",
        value: RegTargetValue::Dword(1),
        min_tier: HardwareTier::LowEnd,
        applies_to_low_end: true,
        requires_relogon: false,
        in_profile: false,
        source: "https://learn.microsoft.com/en-us/windows/deployment/update/waas-wu-settings",
    },
    RegistryTweakSpec {
        id: "wu_no_auto_reboot",
        label: "No reiniciar automáticamente con sesión activa",
        description: "Fija NoAutoRebootWithLoggedOnUsers=1 para evitar reinicios inesperados con la sesión abierta.",
        category: TweakCategory::WindowsUpdate,
        hive: RegHive::Hklm,
        subkey: r"SOFTWARE\Policies\Microsoft\Windows\WindowsUpdate\AU",
        value_name: "NoAutoRebootWithLoggedOnUsers",
        value: RegTargetValue::Dword(1),
        min_tier: HardwareTier::LowEnd,
        applies_to_low_end: true,
        requires_relogon: false,
        in_profile: false,
        source: "https://learn.microsoft.com/en-us/windows/deployment/update/waas-restart",
    },
    // --- OPT-IN: Endurecimiento de seguridad (in_profile: false, con aviso de compatibilidad) ---
    RegistryTweakSpec {
        id: "sec_disable_autorun",
        label: "Desactivar AutoRun en todas las unidades (NoDriveTypeAutoRun=255)",
        description: "Aviso de compatibilidad: bloquea ejecución automática en medios externos; puede afectar botones HotStart o utilidades de discos antiguos.",
        category: TweakCategory::Security,
        hive: RegHive::Hklm,
        subkey: r"SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\Explorer",
        value_name: "NoDriveTypeAutoRun",
        value: RegTargetValue::Dword(255),
        min_tier: HardwareTier::LowEnd,
        applies_to_low_end: true,
        requires_relogon: true,
        in_profile: false,
        source: "https://learn.microsoft.com/en-us/windows/win32/shell/autorun-cmds",
    },
    RegistryTweakSpec {
        id: "sec_disable_llmnr",
        label: "Desactivar LLMNR en cliente DNS (EnableMulticast=0)",
        description: "Aviso de compatibilidad: mitiga suplantación de nombres en red local; redes antiguas sin DNS o mDNS pueden perder resolución por nombre corto.",
        category: TweakCategory::Security,
        hive: RegHive::Hklm,
        subkey: r"SOFTWARE\Policies\Microsoft\Windows NT\DNSClient",
        value_name: "EnableMulticast",
        value: RegTargetValue::Dword(0),
        min_tier: HardwareTier::MidRange,
        applies_to_low_end: false,
        requires_relogon: false,
        in_profile: false,
        source: "https://learn.microsoft.com/en-us/windows/security/operating-system-security/network-security/dns/dns-security",
    },
    RegistryTweakSpec {
        id: "sec_disable_smb1",
        label: "Desactivar servidor SMBv1 heredado (SMB1=0)",
        description: "Aviso de compatibilidad: cierra el protocolo obsoleto SMBv1; NAS antiguos, impresoras de red o PCs Windows XP que solo usen SMBv1 dejarán de conectar.",
        category: TweakCategory::Security,
        hive: RegHive::Hklm,
        subkey: r"SYSTEM\CurrentControlSet\Services\LanmanServer\Parameters",
        value_name: "SMB1",
        value: RegTargetValue::Dword(0),
        min_tier: HardwareTier::LowEnd,
        applies_to_low_end: true,
        requires_relogon: true,
        in_profile: false,
        source: "https://learn.microsoft.com/en-us/windows-server/storage/file-server/troubleshoot/detect-enable-and-disable-smbv1-v2-v3",
    },
];

pub const SERVICE_TWEAKS: &[ServiceTweakSpec] = &[
    ServiceTweakSpec {
        id: "svc_diagtrack",
        service_name: "DiagTrack",
        label: "Experiencias del usuario y telemetría conectadas",
        description: "Detiene y deshabilita DiagTrack en segundo plano.",
        category: TweakCategory::Services,
        action: ServiceTargetAction::DisableAndStop,
        min_tier: HardwareTier::LowEnd,
        applies_to_low_end: true,
        in_profile: true,
        requires_no_printers: false,
        source: "https://learn.microsoft.com/en-us/windows/privacy/configure-windows-diagnostic-data-in-your-organization",
    },
    ServiceTweakSpec {
        id: "svc_dmwappush",
        service_name: "dmwappushservice",
        label: "Servicio de enrutamiento de mensajes push WAP",
        description: "Servicio acompañante de telemetría MDM.",
        category: TweakCategory::Services,
        action: ServiceTargetAction::DisableAndStop,
        min_tier: HardwareTier::LowEnd,
        applies_to_low_end: true,
        in_profile: false,
        requires_no_printers: false,
        source: "https://learn.microsoft.com/en-us/windows-server/security/windows-services/security-guidelines-for-disabling-system-services-in-windows-server",
    },
    ServiceTweakSpec {
        id: "svc_sysmain",
        service_name: "SysMain",
        label: "Superfetch / SysMain (precarga en memoria)",
        description: "Desactiva precarga SysMain en equipos con SSD.",
        category: TweakCategory::Services,
        action: ServiceTargetAction::DisableAndStop,
        min_tier: HardwareTier::MidRange,
        applies_to_low_end: false,
        in_profile: false,
        requires_no_printers: false,
        source: "https://learn.microsoft.com/en-us/windows-server/administration/performance-tuning/subsystem/disk/",
    },
    ServiceTweakSpec {
        id: "svc_maps_broker",
        service_name: "MapsBroker",
        label: "Administrador de mapas descargados (MapsBroker)",
        description: "Pasa a inicio Manual para evitar descargas en segundo plano si no usas Mapas sin conexión.",
        category: TweakCategory::Services,
        action: ServiceTargetAction::ManualStart,
        min_tier: HardwareTier::LowEnd,
        applies_to_low_end: true,
        in_profile: false,
        requires_no_printers: false,
        source: "https://learn.microsoft.com/en-us/windows-server/security/windows-services/security-guidelines-for-disabling-system-services-in-windows-server",
    },
    ServiceTweakSpec {
        id: "svc_wersvc",
        service_name: "WerSvc",
        label: "Servicio de informe de errores de Windows (WerSvc)",
        description: "Pasa a inicio Manual para ejecutarse únicamente bajo demanda ante fallos.",
        category: TweakCategory::Services,
        action: ServiceTargetAction::ManualStart,
        min_tier: HardwareTier::LowEnd,
        applies_to_low_end: true,
        in_profile: false,
        requires_no_printers: false,
        source: "https://learn.microsoft.com/en-us/windows-server/security/windows-services/security-guidelines-for-disabling-system-services-in-windows-server",
    },
    ServiceTweakSpec {
        id: "svc_fax",
        service_name: "Fax",
        label: "Servicio de Fax (Fax)",
        description: "Pasa a inicio Manual cuando está presente en esta edición de Windows.",
        category: TweakCategory::Services,
        action: ServiceTargetAction::ManualStart,
        min_tier: HardwareTier::LowEnd,
        applies_to_low_end: true,
        in_profile: false,
        requires_no_printers: false,
        source: "https://learn.microsoft.com/en-us/windows-server/security/windows-services/security-guidelines-for-disabling-system-services-in-windows-server",
    },
    ServiceTweakSpec {
        id: "svc_retail_demo",
        service_name: "RetailDemo",
        label: "Servicio de demostración comercial (RetailDemo)",
        description: "Pasa a inicio Manual si está instalado en esta edición de Windows.",
        category: TweakCategory::Services,
        action: ServiceTargetAction::ManualStart,
        min_tier: HardwareTier::LowEnd,
        applies_to_low_end: true,
        in_profile: false,
        requires_no_printers: false,
        source: "https://learn.microsoft.com/en-us/windows-hardware/manufacture/desktop/retail-demo-experience",
    },
    ServiceTweakSpec {
        id: "svc_spooler",
        service_name: "Spooler",
        label: "Cola de impresión (Spooler)",
        description: "Solo disponible si no hay impresoras instaladas (incluidas impresoras PDF); pasar a Manual impide imprimir.",
        category: TweakCategory::Services,
        action: ServiceTargetAction::ManualStart,
        min_tier: HardwareTier::MidRange,
        applies_to_low_end: false,
        in_profile: false,
        requires_no_printers: true,
        source: "https://learn.microsoft.com/en-us/windows-server/security/windows-services/security-guidelines-for-disabling-system-services-in-windows-server",
    },
];

/// Tareas programadas de telemetría reversibles (`ITaskService`).
pub const TASK_TWEAKS: &[TaskTweakSpec] = &[
    TaskTweakSpec {
        id: "task_compat_appraiser",
        task_path: r"\Microsoft\Windows\Application Experience\Microsoft Compatibility Appraiser",
        label: "Evaluador de compatibilidad (Microsoft Compatibility Appraiser)",
        description: "Deshabilita la tarea periódica de inventario y telemetría de compatibilidad.",
        category: TweakCategory::TelemetryTasks,
        min_tier: HardwareTier::LowEnd,
        applies_to_low_end: true,
        in_profile: false,
        source: "https://learn.microsoft.com/en-us/windows/privacy/manage-connections-from-windows-operating-system-components-to-microsoft-services",
    },
    TaskTweakSpec {
        id: "task_program_data_updater",
        task_path: r"\Microsoft\Windows\Application Experience\ProgramDataUpdater",
        label: "Actualizador de datos de programas (ProgramDataUpdater)",
        description: "Deshabilita la tarea de recopilación de telemetría de aplicaciones para CEIP.",
        category: TweakCategory::TelemetryTasks,
        min_tier: HardwareTier::LowEnd,
        applies_to_low_end: true,
        in_profile: false,
        source: "https://learn.microsoft.com/en-us/windows/privacy/manage-connections-from-windows-operating-system-components-to-microsoft-services",
    },
    TaskTweakSpec {
        id: "task_ceip_consolidator",
        task_path: r"\Microsoft\Windows\Customer Experience Improvement Program\Consolidator",
        label: "Consolidador de experiencia del cliente (Consolidator)",
        description: "Deshabilita el envío periódico de métricas del programa CEIP.",
        category: TweakCategory::TelemetryTasks,
        min_tier: HardwareTier::LowEnd,
        applies_to_low_end: true,
        in_profile: false,
        source: "https://learn.microsoft.com/en-us/windows/privacy/manage-connections-from-windows-operating-system-components-to-microsoft-services",
    },
    TaskTweakSpec {
        id: "task_usb_ceip",
        task_path: r"\Microsoft\Windows\Customer Experience Improvement Program\UsbCeip",
        label: "Telemetría USB CEIP (UsbCeip)",
        description: "Deshabilita la tarea que recopila estadísticas de controladores host USB para CEIP.",
        category: TweakCategory::TelemetryTasks,
        min_tier: HardwareTier::LowEnd,
        applies_to_low_end: true,
        in_profile: false,
        source: "https://learn.microsoft.com/en-us/windows/privacy/manage-connections-from-windows-operating-system-components-to-microsoft-services",
    },
];

/// Ajustes basados en comandos nativos de System32 con lectura de estado y respaldo propios.
pub const COMMAND_TWEAKS: &[CommandTweakSpec] = &[CommandTweakSpec {
    id: "cmd_hibernation_off",
    kind: CommandTweakKind::DisableHibernation,
    label: "Desactivar hibernación (powercfg /h off)",
    description: "Libera varios GB de disco eliminando hiberfil.sys y deshabilita también el Inicio rápido de Windows.",
    category: TweakCategory::Power,
    min_tier: HardwareTier::MidRange,
    applies_to_low_end: false,
    requires_relogon: false,
    in_profile: false,
    source: "https://learn.microsoft.com/en-us/troubleshoot/windows-client/deployment/disable-and-re-enable-hibernation",
}];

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
            Self::Sz => 1,
            Self::ExpandSz => 2,
            Self::Binary => 3,
            Self::Dword => 4,
            Self::Qword => 11,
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
    pub category: TweakCategory,
    pub hive: RegHive,
    pub subkey: &'static str,
    pub value_name: &'static str,
    pub value: RegTargetValue,
    pub min_tier: HardwareTier,
    pub applies_to_low_end: bool,
    pub requires_relogon: bool,
    pub in_profile: bool,
    pub source: &'static str,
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
    pub description: &'static str,
    pub category: TweakCategory,
    pub action: ServiceTargetAction,
    pub min_tier: HardwareTier,
    pub applies_to_low_end: bool,
    pub in_profile: bool,
    pub requires_no_printers: bool,
    pub source: &'static str,
}

#[derive(Debug, Clone)]
pub struct TaskTweakSpec {
    pub id: &'static str,
    pub task_path: &'static str,
    pub label: &'static str,
    pub description: &'static str,
    pub category: TweakCategory,
    pub min_tier: HardwareTier,
    pub applies_to_low_end: bool,
    pub in_profile: bool,
    pub source: &'static str,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommandTweakKind {
    DisableHibernation,
}

#[derive(Debug, Clone)]
pub struct CommandTweakSpec {
    pub id: &'static str,
    pub kind: CommandTweakKind,
    pub label: &'static str,
    pub description: &'static str,
    pub category: TweakCategory,
    pub min_tier: HardwareTier,
    pub applies_to_low_end: bool,
    pub requires_relogon: bool,
    pub in_profile: bool,
    pub source: &'static str,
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

#[must_use]
pub fn is_allowed_task_path(task_path: &str) -> bool {
    TASK_TWEAKS
        .iter()
        .any(|t| t.task_path.eq_ignore_ascii_case(task_path))
}

#[must_use]
pub fn is_allowed_command_id(id: &str) -> bool {
    COMMAND_TWEAKS.iter().any(|c| c.id.eq_ignore_ascii_case(id))
}

#[must_use]
pub fn find_registry_tweak(id: &str) -> Option<&'static RegistryTweakSpec> {
    REGISTRY_TWEAKS.iter().find(|t| t.id == id)
}

#[must_use]
pub fn find_service_tweak(id: &str) -> Option<&'static ServiceTweakSpec> {
    SERVICE_TWEAKS.iter().find(|s| s.id == id)
}

#[must_use]
pub fn find_task_tweak(id: &str) -> Option<&'static TaskTweakSpec> {
    TASK_TWEAKS.iter().find(|t| t.id == id)
}

#[must_use]
pub fn find_command_tweak(id: &str) -> Option<&'static CommandTweakSpec> {
    COMMAND_TWEAKS.iter().find(|c| c.id == id)
}

/// Genera automáticamente desde `REGISTRY_TWEAKS` la lista ordenada y sin duplicados de claves
/// `HKCU` que deben excluirse de la virtualización de escritura en el manifiesto MSIX.
#[must_use]
pub fn hkcu_keys_for_manifest() -> Vec<String> {
    let mut keys = BTreeSet::new();
    for spec in REGISTRY_TWEAKS {
        if spec.hive == RegHive::Hkcu {
            keys.insert(format!(r"HKEY_CURRENT_USER\{}", spec.subkey));
        }
    }
    keys.into_iter().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn extract_doc_excluded_keys(doc: &str) -> Vec<String> {
        let mut keys = BTreeSet::new();
        for line in doc.lines() {
            if let Some(start) = line.find("<virtualization:ExcludedKey>") {
                let after = &line[start + "<virtualization:ExcludedKey>".len()..];
                if let Some(end) = after.find("</virtualization:ExcludedKey>") {
                    keys.insert(after[..end].trim().to_string());
                }
            }
        }
        keys.into_iter().collect()
    }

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

    #[test]
    fn all_tweaks_have_unique_ids_and_sources() {
        let mut ids = std::collections::HashSet::new();
        for t in REGISTRY_TWEAKS {
            assert!(ids.insert(t.id), "id duplicado: {}", t.id);
            assert!(t.source.starts_with("https://"), "sin fuente: {}", t.id);
        }
        for s in SERVICE_TWEAKS {
            assert!(ids.insert(s.id), "id duplicado: {}", s.id);
            assert!(s.source.starts_with("https://"), "sin fuente: {}", s.id);
        }
        for k in TASK_TWEAKS {
            assert!(ids.insert(k.id), "id duplicado: {}", k.id);
            assert!(!k.in_profile);
            assert!(k.source.starts_with("https://"), "sin fuente: {}", k.id);
        }
        for c in COMMAND_TWEAKS {
            assert!(ids.insert(c.id), "id duplicado: {}", c.id);
            assert!(!c.in_profile);
            assert!(c.source.starts_with("https://"), "sin fuente: {}", c.id);
        }
    }

    #[test]
    fn hkcu_keys_for_manifest_are_unique_sorted_and_prefixed() {
        let keys = hkcu_keys_for_manifest();
        assert!(!keys.is_empty());
        assert!(keys.windows(2).all(|w| w[0] < w[1]));
        assert!(keys.iter().all(|k| k.starts_with(r"HKEY_CURRENT_USER\")));
        for spec in REGISTRY_TWEAKS.iter().filter(|t| t.hive == RegHive::Hkcu) {
            let expected = format!(r"HKEY_CURRENT_USER\{}", spec.subkey);
            assert!(keys.contains(&expected), "falta clave HKCU: {expected}");
        }
    }

    #[test]
    fn store_manifest_doc_matches_hkcu_keys() {
        let doc = include_str!("../../../docs/STORE.md");
        let documented = extract_doc_excluded_keys(doc);
        let generated = hkcu_keys_for_manifest();
        assert_eq!(
            documented, generated,
            "docs/STORE.md tiene claves <virtualization:ExcludedKey> desfasadas respecto a REGISTRY_TWEAKS"
        );
    }
}
