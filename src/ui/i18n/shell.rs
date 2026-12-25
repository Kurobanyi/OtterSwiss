//! IN-02: textos de la ventana (título, aviso de actualización), de la cola de instalación y de los diálogos
//! nativos que salen antes de abrir Dioxus (WebView2 que falta, error inesperado).

pub struct ShellStrings {
    pub window_title: &'static str,
    pub window_title_archiver: &'static str,
    pub webview2_title: &'static str,
    pub webview2_ask: &'static str,
    pub webview2_not_detected: &'static str,
    pub webview2_failed: fn(&dyn std::fmt::Display) -> String,
    pub panic_title: &'static str,
    pub panic_intro: &'static str,
    pub panic_unknown: &'static str,
    pub download_and_install: &'static str,
    pub release_notes: &'static str,
    pub update_available_v: fn(&dyn std::fmt::Display) -> String,
    pub current_version_v_new_version: fn(&dyn std::fmt::Display, &dyn std::fmt::Display) -> String,
    pub downloading: fn(&dyn std::fmt::Display) -> String,
    pub installing_dep: fn(&dyn std::fmt::Display) -> String,
    pub dep_installed: fn(&dyn std::fmt::Display) -> String,
    pub queue_apps: fn(&dyn std::fmt::Display) -> String,
    pub standard_mode: &'static str,
    pub standard_mode_hint: &'static str,
    pub relaunch_as_admin: &'static str,
    pub navigation: &'static str,
    /// Etiquetas de sección en la barra de navegación, en el orden de `ActiveTab::ALL`.
    pub page_labels: [&'static str; 13],
    /// Descripción bajo el título de cada página, en el orden de `ActiveTab::ALL`.
    pub page_descriptions: [&'static str; 13],
    pub quick_search: &'static str,
    pub quick_search_placeholder: &'static str,
    pub quick_search_empty: &'static str,
    pub quick_search_hint: &'static str,
    pub quick_search_open_aria: &'static str,
}

pub static ES: ShellStrings = ShellStrings {
    window_title: "OtterSwiss — Suite Nativa Win32",
    window_title_archiver: "OtterSwiss — Archivador",
    webview2_title: "OtterSwiss — Falta WebView2",
    webview2_ask: "OtterSwiss necesita Microsoft Edge WebView2 Runtime para mostrar su ventana y no está instalado.\n\n\
        ¿Descargarlo e instalarlo ahora desde Microsoft? (unos 2 MB, verificado antes de ejecutarse)",
    webview2_not_detected: "WebView2 se instaló pero todavía no se detecta. Vuelve a abrir OtterSwiss.",
    webview2_failed: |e| {
        format!(
            "No se pudo instalar WebView2: {e}\n\nInstálalo desde \
             https://developer.microsoft.com/microsoft-edge/webview2/ y vuelve a abrir OtterSwiss."
        )
    },
    panic_title: "OtterSwiss — Error inesperado",
    panic_intro: "OtterSwiss se cerró por un error inesperado:",
    panic_unknown: "error desconocido",
    download_and_install: "Descargar e instalar",
    release_notes: "Notas de la versión:",
    update_available_v: |a0| format!("Actualización disponible: v{a0}"),
    current_version_v_new_version: |pkg_ver, a1| {
        format!("Versión actual: v{pkg_ver} → Nueva versión: v{a1}")
    },
    downloading: |a0| format!("Descargando {a0}%…"),
    installing_dep: |dep_id| format!("Instalando '{dep_id}'…"),
    dep_installed: |dep_id| format!("'{dep_id}' instalado."),
    queue_apps: |apps| format!("Cola: {apps}…"),
    standard_mode: "Modo estándar",
    standard_mode_hint: "Lo que cambia el sistema (optimizar, Debloater, DNS, drivers, tienda, servicios/equipo al inicio) y parte de la limpieza piden administrador; el resto funciona así.",
    relaunch_as_admin: "Reabrir como administrador",
    navigation: "Secciones",
    page_labels: [
        "Inicio",
        "Limpiador",
        "Debloater",
        "DNS",
        "Drivers",
        "Archivos",
        "Herramientas",
        "Desinstalador",
        "Arranque",
        "Espacio",
        "Monitor",
        "Hardware",
        "Sensores",
    ],
    page_descriptions: [
        "Resumen del equipo y optimización con respaldo para revertir.",
        "Libera espacio borrando temporales, cachés y la papelera.",
        "Quita apps preinstaladas y desactiva anuncios y telemetría.",
        "Mide y cambia los servidores DNS de tus adaptadores de red.",
        "Revisa tus dispositivos y busca drivers actualizados.",
        "Comprime y extrae archivos ZIP, 7Z y TAR.GZ.",
        "Instala apps, runtimes y el menú contextual del Explorador.",
        "Desinstala programas y borra lo que dejan atrás.",
        "Controla qué programas, tareas y servicios arrancan con Windows.",
        "Analiza el consumo de espacio en disco y encuentra duplicados para reciclar.",
        "Supervisa el rendimiento del sistema en tiempo real y revisa conexiones de red.",
        "Especificaciones detalladas de tu equipo y salud S.M.A.R.T./NVMe.",
        "Temperaturas de CPU y GPU en tiempo real.",
    ],
    quick_search: "Búsqueda rápida",
    quick_search_placeholder: "Buscar sección o herramienta…",
    quick_search_empty: "No se encontraron resultados.",
    quick_search_hint: "↑↓ navegar · Enter abrir · Esc cerrar",
    quick_search_open_aria: "Abrir búsqueda rápida (Ctrl+K)",
};

pub static EN: ShellStrings = ShellStrings {
    window_title: "OtterSwiss — Native Win32 Suite",
    window_title_archiver: "OtterSwiss — Archiver",
    webview2_title: "OtterSwiss — WebView2 required",
    webview2_ask: "OtterSwiss needs the Microsoft Edge WebView2 Runtime to show its window, and it is not installed.\n\n\
        Download and install it now from Microsoft? (about 2 MB, verified before running)",
    webview2_not_detected: "WebView2 was installed but is not detected yet. Restart OtterSwiss.",
    webview2_failed: |e| {
        format!(
            "WebView2 could not be installed: {e}\n\nInstall it from \
             https://developer.microsoft.com/microsoft-edge/webview2/ and open OtterSwiss again."
        )
    },
    panic_title: "OtterSwiss — Unexpected error",
    panic_intro: "OtterSwiss closed because of an unexpected error:",
    panic_unknown: "unknown error",
    download_and_install: "Download and Install",
    release_notes: "Release Notes:",
    update_available_v: |a0| format!("Update available: v{a0}"),
    current_version_v_new_version: |pkg_ver, a1| {
        format!("Current version: v{pkg_ver} → New version: v{a1}")
    },
    downloading: |a0| format!("Downloading {a0}%…"),
    installing_dep: |dep_id| format!("Installing '{dep_id}'…"),
    dep_installed: |dep_id| format!("'{dep_id}' installed."),
    queue_apps: |apps| format!("Queue: {apps}…"),
    standard_mode: "Standard mode",
    standard_mode_hint: "What changes the system (optimizer, Debloater, DNS, drivers, store, machine/service startup) and part of the cleanup need an administrator; the rest works as is.",
    relaunch_as_admin: "Reopen as administrator",
    navigation: "Sections",
    page_labels: [
        "Home",
        "Cleaner",
        "Debloater",
        "DNS",
        "Drivers",
        "Archiver",
        "Tools & Store",
        "Uninstaller",
        "Startup",
        "Space",
        "Monitor",
        "Hardware",
        "Sensors",
    ],
    page_descriptions: [
        "System overview and optimization with a backup to revert.",
        "Free up space by deleting temporary files, caches and the Recycle Bin.",
        "Remove preinstalled apps and turn off ads and telemetry.",
        "Measure and change the DNS servers of your network adapters.",
        "Review your devices and look for updated drivers.",
        "Compress and extract ZIP, 7Z and TAR.GZ files.",
        "Install apps, runtimes and the File Explorer context menu.",
        "Uninstall programs and remove what they leave behind.",
        "Manage which apps, tasks and services launch with Windows.",
        "Analyze disk space usage and safely find duplicates to recycle.",
        "Monitor system performance in live and inspect active network connections.",
        "Detailed PC specifications and S.M.A.R.T./NVMe storage health.",
        "Live CPU and GPU temperatures.",
    ],
    quick_search: "Quick search",
    quick_search_placeholder: "Search sections or tools…",
    quick_search_empty: "No matching results found.",
    quick_search_hint: "↑↓ navigate · Enter open · Esc close",
    quick_search_open_aria: "Open quick search (Ctrl+K)",
};

pub static PT: ShellStrings = ShellStrings {
    window_title: "OtterSwiss — Suíte Nativa Win32",
    window_title_archiver: "OtterSwiss — Arquivador",
    webview2_title: "OtterSwiss — WebView2 necessário",
    webview2_ask: "O OtterSwiss precisa do Microsoft Edge WebView2 Runtime para exibir sua janela, e ele não está instalado.\n\n\
        Baixar e instalar agora da Microsoft? (cerca de 2 MB, verificado antes de executar)",
    webview2_not_detected: "O WebView2 foi instalado, mas ainda não foi detectado. Reinicie o OtterSwiss.",
    webview2_failed: |e| {
        format!(
            "Não foi possível instalar o WebView2: {e}\n\nInstale em \
             https://developer.microsoft.com/microsoft-edge/webview2/ e abra o OtterSwiss novamente."
        )
    },
    panic_title: "OtterSwiss — Erro inesperado",
    panic_intro: "O OtterSwiss foi fechado devido a um erro inesperado:",
    panic_unknown: "erro desconhecido",
    download_and_install: "Baixar e instalar",
    release_notes: "Notas da versão:",
    update_available_v: |a0| format!("Atualização disponível: v{a0}"),
    current_version_v_new_version: |pkg_ver, a1| {
        format!("Versão atual: v{pkg_ver} → Nova versão: v{a1}")
    },
    downloading: |a0| format!("Baixando {a0}%…"),
    installing_dep: |dep_id| format!("Instalando '{dep_id}'…"),
    dep_installed: |dep_id| format!("'{dep_id}' instalado."),
    queue_apps: |apps| format!("Fila: {apps}…"),
    standard_mode: "Modo padrão",
    standard_mode_hint: "Alterações no sistema (otimizador, Debloater, DNS, drivers, loja, inicialização) e parte da limpeza exigem administrador; o restante funciona assim.",
    relaunch_as_admin: "Reabrir como administrador",
    navigation: "Seções",
    page_labels: [
        "Início",
        "Limpeza",
        "Debloater",
        "DNS",
        "Drivers",
        "Arquivos",
        "Ferramentas",
        "Desinstalador",
        "Inicialização",
        "Espaço",
        "Monitor",
        "Hardware",
        "Sensores",
    ],
    page_descriptions: [
        "Resumo do sistema e otimização com backup para reverter.",
        "Libere espaço apagando temporários, caches e a Lixeira.",
        "Remova apps pré-instalados e desative anúncios e telemetria.",
        "Meça e altere os servidores DNS dos seus adaptadores de rede.",
        "Verifique seus dispositivos e busque drivers atualizados.",
        "Compacte e extraia arquivos ZIP, 7Z e TAR.GZ.",
        "Instale apps, runtimes e o menu de contexto do Explorador.",
        "Desinstale programas e remova resíduos.",
        "Controle quais apps, tarefas e serviços iniciam com o Windows.",
        "Analise o uso do disco e encontre duplicados com segurança.",
        "Monitore o desempenho do sistema e conexões de rede em tempo real.",
        "Especificações detalhadas do PC e saúde S.M.A.R.T./NVMe.",
        "Temperaturas de CPU e GPU em tempo real.",
    ],
    quick_search: "Busca rápida",
    quick_search_placeholder: "Buscar seção ou ferramenta…",
    quick_search_empty: "Nenhum resultado encontrado.",
    quick_search_hint: "↑↓ navegar · Enter abrir · Esc fechar",
    quick_search_open_aria: "Abrir busca rápida (Ctrl+K)",
};

pub static FR: ShellStrings = ShellStrings {
    window_title: "OtterSwiss — Suite Native Win32",
    window_title_archiver: "OtterSwiss — Archiveur",
    webview2_title: "OtterSwiss — WebView2 requis",
    webview2_ask: "OtterSwiss a besoin de Microsoft Edge WebView2 Runtime pour afficher sa fenêtre, et il n'est pas installé.\n\n\
        Le télécharger et l'installer maintenant depuis Microsoft ? (environ 2 Mo, vérifié avant exécution)",
    webview2_not_detected: "WebView2 a été installé mais n'est pas encore détecté. Redémarrez OtterSwiss.",
    webview2_failed: |e| {
        format!(
            "Impossible d'installer WebView2 : {e}\n\nInstallez-le depuis \
             https://developer.microsoft.com/microsoft-edge/webview2/ puis relancez OtterSwiss."
        )
    },
    panic_title: "OtterSwiss — Erreur inattendue",
    panic_intro: "OtterSwiss s'est fermé suite à une erreur inattendue :",
    panic_unknown: "erreur inconnue",
    download_and_install: "Télécharger et installer",
    release_notes: "Notes de version :",
    update_available_v: |a0| format!("Mise à jour disponible : v{a0}"),
    current_version_v_new_version: |pkg_ver, a1| {
        format!("Version actuelle : v{pkg_ver} → Nouvelle version : v{a1}")
    },
    downloading: |a0| format!("Téléchargement {a0}%…"),
    installing_dep: |dep_id| format!("Installation de '{dep_id}'…"),
    dep_installed: |dep_id| format!("'{dep_id}' installé."),
    queue_apps: |apps| format!("File d'attente : {apps}…"),
    standard_mode: "Mode standard",
    standard_mode_hint: "Les modifications système (optimiseur, Debloater, DNS, pilotes, boutique, démarrage) et une partie du nettoyage exigent les droits administrateur.",
    relaunch_as_admin: "Relancer en administrateur",
    navigation: "Sections",
    page_labels: [
        "Accueil",
        "Nettoyeur",
        "Debloater",
        "DNS",
        "Pilotes",
        "Archives",
        "Outils",
        "Désinstalleur",
        "Démarrage",
        "Espace",
        "Moniteur",
        "Matériel",
        "Capteurs",
    ],
    page_descriptions: [
        "Aperçu du système et optimisation avec sauvegarde de restauration.",
        "Libérez de l'espace en supprimant fichiers temporaires, caches et Corbeille.",
        "Supprimez les applications préinstallées, publicités et télémétrie.",
        "Mesurez et modifiez les serveurs DNS de vos cartes réseau.",
        "Vérifiez vos périphériques et recherchez des pilotes à jour.",
        "Compressez et extrayez des archives ZIP, 7Z et TAR.GZ.",
        "Installez des applications, runtimes et le menu contextuel de l'Explorateur.",
        "Désinstallez des programmes et nettoyez leurs résidus.",
        "Gérez les applications, tâches et services lancés avec Windows.",
        "Analysez l'espace disque et détectez les doublons en toute sécurité.",
        "Surveillez les performances système et les connexions réseau en direct.",
        "Spécifications détaillées du PC et santé S.M.A.R.T./NVMe.",
        "Températures CPU et GPU en temps réel.",
    ],
    quick_search: "Recherche rapide",
    quick_search_placeholder: "Rechercher une section ou un outil…",
    quick_search_empty: "Aucun résultat trouvé.",
    quick_search_hint: "↑↓ naviguer · Entrée ouvrir · Échap fermer",
    quick_search_open_aria: "Ouvrir la recherche rapide (Ctrl+K)",
};

pub static DE: ShellStrings = ShellStrings {
    window_title: "OtterSwiss — Native Win32 Suite",
    window_title_archiver: "OtterSwiss — Archivierer",
    webview2_title: "OtterSwiss — WebView2 erforderlich",
    webview2_ask: "OtterSwiss benötigt die Microsoft Edge WebView2 Runtime, die nicht installiert ist.\n\n\
        Jetzt von Microsoft herunterladen und installieren? (ca. 2 MB, vor Ausführung geprüft)",
    webview2_not_detected: "WebView2 wurde installiert, aber noch nicht erkannt. Starten Sie OtterSwiss neu.",
    webview2_failed: |e| {
        format!(
            "WebView2 konnte nicht installiert werden: {e}\n\nInstallieren Sie es von \
             https://developer.microsoft.com/microsoft-edge/webview2/ und starten Sie OtterSwiss erneut."
        )
    },
    panic_title: "OtterSwiss — Unerwarteter Fehler",
    panic_intro: "OtterSwiss wurde wegen eines unerwarteten Fehlers geschlossen:",
    panic_unknown: "unbekannter Fehler",
    download_and_install: "Herunterladen & installieren",
    release_notes: "Versionshinweise:",
    update_available_v: |a0| format!("Update verfügbar: v{a0}"),
    current_version_v_new_version: |pkg_ver, a1| {
        format!("Aktuelle Version: v{pkg_ver} → Neue Version: v{a1}")
    },
    downloading: |a0| format!("Herunterladen {a0}%…"),
    installing_dep: |dep_id| format!("'{dep_id}' wird installiert…"),
    dep_installed: |dep_id| format!("'{dep_id}' installiert."),
    queue_apps: |apps| format!("Warteschlange: {apps}…"),
    standard_mode: "Standardmodus",
    standard_mode_hint: "Systemänderungen (Optimierer, Debloater, DNS, Treiber, Store, Autostart) und Teile der Bereinigung erfordern Administratorrechte.",
    relaunch_as_admin: "Als Administrator neu starten",
    navigation: "Bereiche",
    page_labels: [
        "Start",
        "Bereinigung",
        "Debloater",
        "DNS",
        "Treiber",
        "Archive",
        "Werkzeuge",
        "Deinstaller",
        "Autostart",
        "Speicher",
        "Monitor",
        "Hardware",
        "Sensoren",
    ],
    page_descriptions: [
        "Systemübersicht und Optimierung mit Sicherung zum Zurücksetzen.",
        "Speicherplatz durch Löschen temporärer Dateien, Caches und Papierkorb freigeben.",
        "Vorinstallierte Apps entfernen sowie Werbung und Telemetrie deaktivieren.",
        "DNS-Server Ihrer Netzwerkadapter messen und ändern.",
        "Geräte prüfen und nach aktualisierten Treibern suchen.",
        "ZIP-, 7Z- und TAR.GZ-Archive komprimieren und entpacken.",
        "Apps, Runtimes und das Explorer-Kontextmenü installieren.",
        "Programme deinstallieren und Rückstände entfernen.",
        "Apps, Aufgaben und Dienste beim Windows-Start verwalten.",
        "Speicherbelegung analysieren und Duplikate sicher recyceln.",
        "Systemleistung und aktive Netzwerkverbindungen live überwachen.",
        "Detaillierte PC-Spezifikationen und S.M.A.R.T./NVMe-Zustand.",
        "CPU- und GPU-Temperaturen in Echtzeit.",
    ],
    quick_search: "Schnellsuche",
    quick_search_placeholder: "Bereich oder Werkzeug suchen…",
    quick_search_empty: "Keine Treffer gefunden.",
    quick_search_hint: "↑↓ navigieren · Enter öffnen · Esc schließen",
    quick_search_open_aria: "Schnellsuche öffnen (Ctrl+K)",
};

pub static IT: ShellStrings = ShellStrings {
    window_title: "OtterSwiss — Suite Nativa Win32",
    window_title_archiver: "OtterSwiss — Archiviatore",
    webview2_title: "OtterSwiss — WebView2 richiesto",
    webview2_ask: "OtterSwiss richiede Microsoft Edge WebView2 Runtime per mostrare la finestra, ma non è installato.\n\n\
        Scaricarlo e installarlo ora da Microsoft? (circa 2 MB, verificato prima dell'esecuzione)",
    webview2_not_detected: "WebView2 è stato installato ma non è ancora rilevato. Riavvia OtterSwiss.",
    webview2_failed: |e| {
        format!(
            "Impossibile installare WebView2: {e}\n\nInstallalo da \
             https://developer.microsoft.com/microsoft-edge/webview2/ e riapri OtterSwiss."
        )
    },
    panic_title: "OtterSwiss — Errore imprevisto",
    panic_intro: "OtterSwiss si è chiuso a causa di un errore imprevisto:",
    panic_unknown: "errore sconosciuto",
    download_and_install: "Scarica e installa",
    release_notes: "Note di rilascio:",
    update_available_v: |a0| format!("Aggiornamento disponibile: v{a0}"),
    current_version_v_new_version: |pkg_ver, a1| {
        format!("Versione attuale: v{pkg_ver} → Nuova versione: v{a1}")
    },
    downloading: |a0| format!("Download {a0}%…"),
    installing_dep: |dep_id| format!("Installazione di '{dep_id}'…"),
    dep_installed: |dep_id| format!("'{dep_id}' installato."),
    queue_apps: |apps| format!("Coda: {apps}…"),
    standard_mode: "Modalità standard",
    standard_mode_hint: "Le modifiche di sistema (ottimizzatore, Debloater, DNS, driver, store, avvio) e parte della pulizia richiedono diritti di amministratore.",
    relaunch_as_admin: "Riapri come amministratore",
    navigation: "Sezioni",
    page_labels: [
        "Home",
        "Pulizia",
        "Debloater",
        "DNS",
        "Driver",
        "Archivi",
        "Strumenti",
        "Disinstalla",
        "Avvio",
        "Spazio",
        "Monitor",
        "Hardware",
        "Sensori",
    ],
    page_descriptions: [
        "Panoramica del sistema e ottimizzazione con backup di ripristino.",
        "Libera spazio eliminando file temporanei, cache e Cestino.",
        "Rimuovi app preinstallate e disattiva annunci e telemetria.",
        "Misura e cambia i server DNS delle schede di rete.",
        "Controlla i dispositivi e cerca driver aggiornati.",
        "Comprimi ed estrai archivi ZIP, 7Z e TAR.GZ.",
        "Installa app, runtime e il menu contestuale di Esplora file.",
        "Disinstalla programmi e rimuovi i file residui.",
        "Gestisci app, attività e servizi all'avvio di Windows.",
        "Analizza lo spazio su disco e trova duplicati in sicurezza.",
        "Monitora prestazioni di sistema e connessioni di rete in tempo reale.",
        "Specifiche dettagliate del PC e stato S.M.A.R.T./NVMe.",
        "Temperature CPU e GPU in tempo reale.",
    ],
    quick_search: "Ricerca rapida",
    quick_search_placeholder: "Cerca sezione o strumento…",
    quick_search_empty: "Nessun risultato trovato.",
    quick_search_hint: "↑↓ naviga · Invio apri · Esc chiudi",
    quick_search_open_aria: "Apri ricerca rapida (Ctrl+K)",
};

pub static JA: ShellStrings = ShellStrings {
    window_title: "OtterSwiss — Win32 ネイティブスイート",
    window_title_archiver: "OtterSwiss — アーカイバ",
    webview2_title: "OtterSwiss — WebView2 が必要です",
    webview2_ask: "OtterSwiss の表示には Microsoft Edge WebView2 Runtime が必要です。\n\n\
        Microsoft から今すぐダウンロードしてインストールしますか？（約 2 MB、実行前に署名検証）",
    webview2_not_detected: "WebView2 はインストールされましたがまだ検出されません。OtterSwiss を再起動してください。",
    webview2_failed: |e| {
        format!(
            "WebView2 をインストールできませんでした: {e}\n\n\
             https://developer.microsoft.com/microsoft-edge/webview2/ からインストールしてください。"
        )
    },
    panic_title: "OtterSwiss — 予期しないエラー",
    panic_intro: "予期しないエラーにより OtterSwiss を終了しました:",
    panic_unknown: "不明なエラー",
    download_and_install: "ダウンロードしてインストール",
    release_notes: "リリースノート:",
    update_available_v: |a0| format!("アップデート利用可能: v{a0}"),
    current_version_v_new_version: |pkg_ver, a1| {
        format!("現在のバージョン: v{pkg_ver} → 新バージョン: v{a1}")
    },
    downloading: |a0| format!("ダウンロード中 {a0}%…"),
    installing_dep: |dep_id| format!("'{dep_id}' をインストール中…"),
    dep_installed: |dep_id| format!("'{dep_id}' をインストールしました。"),
    queue_apps: |apps| format!("待機中: {apps}…"),
    standard_mode: "標準モード",
    standard_mode_hint: "システム設定の変更（最適化、Debloater、DNS、ドライバ、ストア、スタートアップ）と一部のクリーンアップには管理者権限が必要です。",
    relaunch_as_admin: "管理者として再起動",
    navigation: "セクション",
    page_labels: [
        "ホーム",
        "クリーナー",
        "Debloater",
        "DNS",
        "ドライバ",
        "アーカイブ",
        "ツール",
        "アンインストール",
        "スタートアップ",
        "容量分析",
        "モニター",
        "ハードウェア",
        "センサー",
    ],
    page_descriptions: [
        "システム概要と復元バックアップ付きの最適化。",
        "一時ファイル、キャッシュ、ごみ箱を削除して空き容量を確保します。",
        "プリインストールアプリや広告・テレメトリを無効化・削除します。",
        "ネットワークアダプターの DNS サーバーを計測・変更します。",
        "デバイスを確認し、最新ドライバを検索します。",
        "ZIP、7Z、TAR.GZ ファイルを圧縮・展開します。",
        "アプリ、ランタイム、エクスプローラーのコンテキストメニューを導入します。",
        "プログラムをアンインストールし、残存ファイルを削除します。",
        "Windows 起動時のアプリ、タスク、サービスを管理します。",
        "ディスク使用量を分析し、重複ファイルを安全に整理します。",
        "システム性能とネットワーク接続をリアルタイム監視します。",
        "PC の詳細仕様と S.M.A.R.T./NVMe 健全性を確認します。",
        "CPU と GPU の温度をリアルタイム表示します。",
    ],
    quick_search: "クイック検索",
    quick_search_placeholder: "セクションやツールを検索…",
    quick_search_empty: "一致する結果が見つかりません。",
    quick_search_hint: "↑↓ 移動 · Enter 開く · Esc 閉じる",
    quick_search_open_aria: "クイック検索を開く (Ctrl+K)",
};

pub static ZH: ShellStrings = ShellStrings {
    window_title: "OtterSwiss — 原生 Win32 工具套件",
    window_title_archiver: "OtterSwiss — 压缩管理器",
    webview2_title: "OtterSwiss — 需要 WebView2",
    webview2_ask: "OtterSwiss 需要 Microsoft Edge WebView2 Runtime 才能显示窗口，当前尚未安装。\n\n\
        是否立即从 Microsoft 下载并安装？（约 2 MB，运行前会进行签名校验）",
    webview2_not_detected: "已安装 WebView2，但尚未检测到。请重新启动 OtterSwiss。",
    webview2_failed: |e| {
        format!(
            "无法安装 WebView2：{e}\n\n请从 \
             https://developer.microsoft.com/microsoft-edge/webview2/ 安装后重新打开 OtterSwiss。"
        )
    },
    panic_title: "OtterSwiss — 意外错误",
    panic_intro: "OtterSwiss 因意外错误而关闭：",
    panic_unknown: "未知错误",
    download_and_install: "下载并安装",
    release_notes: "发行说明：",
    update_available_v: |a0| format!("发现新版本：v{a0}"),
    current_version_v_new_version: |pkg_ver, a1| format!("当前版本：v{pkg_ver} → 新版本：v{a1}"),
    downloading: |a0| format!("正在下载 {a0}%…"),
    installing_dep: |dep_id| format!("正在安装 '{dep_id}'…"),
    dep_installed: |dep_id| format!("'{dep_id}' 已安装。"),
    queue_apps: |apps| format!("队列：{apps}…"),
    standard_mode: "标准模式",
    standard_mode_hint: "涉及系统更改的功能（优化、精简、DNS、驱动、应用商店、启动项）和部分清理需要管理员权限。",
    relaunch_as_admin: "以管理员身份重启",
    navigation: "导航",
    page_labels: [
        "主页",
        "清理",
        "精简",
        "DNS",
        "驱动",
        "压缩",
        "工具",
        "卸载",
        "启动项",
        "空间",
        "监视器",
        "硬件",
        "传感器",
    ],
    page_descriptions: [
        "系统概览与带备份还原的一键优化。",
        "清理临时文件、缓存和回收站以释放空间。",
        "移除预装应用并关闭广告与遥测。",
        "测试并切换网络适配器的 DNS 服务器。",
        "检查设备并搜索更新的驱动程序。",
        "压缩和解压 ZIP、7Z 与 TAR.GZ 文件。",
        "安装应用、运行库及资源管理器右键菜单。",
        "卸载程序并清理残留文件。",
        "管理随 Windows 启动的应用、计划任务和服务。",
        "分析磁盘空间占用并安全清理重复文件。",
        "实时监控系统性能与活跃网络连接。",
        "查看详细的硬件规格与 S.M.A.R.T./NVMe 健康状态。",
        "实时查看 CPU 和 GPU 温度。",
    ],
    quick_search: "快速搜索",
    quick_search_placeholder: "搜索页面或工具…",
    quick_search_empty: "未找到匹配结果。",
    quick_search_hint: "↑↓ 移动 · Enter 打开 · Esc 关闭",
    quick_search_open_aria: "打开快速搜索 (Ctrl+K)",
};

pub static LT: ShellStrings = ShellStrings {
    window_title: "OtterSwiss — Gimtasis Win32 rinkinys",
    window_title_archiver: "OtterSwiss — Archyvatorius",
    webview2_title: "OtterSwiss — Reikalinga WebView2",
    webview2_ask: "OtterSwiss reikia Microsoft Edge WebView2 Runtime langui rodyti, tačiau jis neįdiegtas.\n\n\
        Atsisiųsti ir įdiegti dabar iš Microsoft? (apie 2 MB, patikrinama prieš paleidžiant)",
    webview2_not_detected: "WebView2 įdiegta, bet dar neaptinkama. Paleiskite OtterSwiss iš naujo.",
    webview2_failed: |e| {
        format!(
            "Nepavyko įdiegti WebView2: {e}\n\nĮdiekite ją iš \
             https://developer.microsoft.com/microsoft-edge/webview2/ ir vėl atidarykite OtterSwiss."
        )
    },
    panic_title: "OtterSwiss — Netikėta klaida",
    panic_intro: "OtterSwiss užsidarė dėl netikėtos klaidos:",
    panic_unknown: "nežinoma klaida",
    download_and_install: "Atsisiųsti ir įdiegti",
    release_notes: "Laidos pastabos:",
    update_available_v: |a0| format!("Yra atnaujinimas: v{a0}"),
    current_version_v_new_version: |pkg_ver, a1| {
        format!("Dabartinė versija: v{pkg_ver} → Nauja versija: v{a1}")
    },
    downloading: |a0| format!("Atsisiunčiama {a0}%…"),
    installing_dep: |dep_id| format!("Įdiegiama „{dep_id}“…"),
    dep_installed: |dep_id| format!("„{dep_id}“ įdiegta."),
    queue_apps: |apps| format!("Eilė: {apps}…"),
    standard_mode: "Standartinis režimas",
    standard_mode_hint: "Sistemos pakeitimams (optimizavimas, Debloater, DNS, tvarkyklės, parduotuvė, paleisties elementai) ir daliai valymo reikia administratoriaus teisių.",
    relaunch_as_admin: "Paleisti iš naujo kaip administratorius",
    navigation: "Skiltys",
    page_labels: [
        "Pradžia",
        "Valiklis",
        "Debloater",
        "DNS",
        "Tvarkyklės",
        "Archyvai",
        "Įrankiai",
        "Šalintuvas",
        "Paleistis",
        "Vieta",
        "Monitorius",
        "Įranga",
        "Jutikliai",
    ],
    page_descriptions: [
        "Sistemos apžvalga ir optimizavimas su atsargine kopija atkūrimui.",
        "Atlaisvinkite vietos ištrindami laikinuosius failus, podėlius ir Šiukšlinę.",
        "Pašalinkite iš anksto įdiegtas programas ir išjunkite reklamas bei telemetriją.",
        "Išmatuokite ir pakeiskite tinklo adapterių DNS serverius.",
        "Peržiūrėkite įrenginius ir ieškokite atnaujintų tvarkyklių.",
        "Glauskite ir išskleiskite ZIP, 7Z bei TAR.GZ failus.",
        "Įdiekite programas, vykdymo aplinkas ir Failų naršyklės kontekstinį meniu.",
        "Pašalinkite programas ir ištrinkite jų likučius.",
        "Valdykite, kurios programos, užduotys ir paslaugos paleidžiamos kartu su Windows.",
        "Analizuokite disko vietos naudojimą ir saugiai raskite dublikatus.",
        "Stebėkite sistemos našumą realiuoju laiku ir peržiūrėkite tinklo ryšius.",
        "Išsamios kompiuterio specifikacijos ir S.M.A.R.T./NVMe būklė.",
        "CPU ir GPU temperatūros realiuoju laiku.",
    ],
    quick_search: "Greitoji paieška",
    quick_search_placeholder: "Ieškoti skilties arba įrankio…",
    quick_search_empty: "Rezultatų nerasta.",
    quick_search_hint: "↑↓ naršyti · Enter atidaryti · Esc uždaryti",
    quick_search_open_aria: "Atidaryti greitąją paiešką (Ctrl+K)",
};

pub static HI: ShellStrings = ShellStrings {
    window_title: "OtterSwiss — नेटिव Win32 सुइट",
    window_title_archiver: "OtterSwiss — आर्काइवर",
    webview2_title: "OtterSwiss — WebView2 आवश्यक है",
    webview2_ask: "विंडो दिखाने के लिए OtterSwiss को Microsoft Edge WebView2 Runtime की आवश्यकता है, और यह इंस्टॉल नहीं है।\n\n\
        क्या इसे अभी Microsoft से डाउनलोड और इंस्टॉल करें? (लगभग 2 MB, चलाने से पहले सत्यापित)",
    webview2_not_detected: "WebView2 इंस्टॉल हो गया लेकिन अभी तक पहचाना नहीं गया। OtterSwiss को पुनः आरंभ करें।",
    webview2_failed: |e| {
        format!(
            "WebView2 इंस्टॉल नहीं हो सका: {e}\n\nइसे \
             https://developer.microsoft.com/microsoft-edge/webview2/ से इंस्टॉल करें और OtterSwiss को फिर खोलें।"
        )
    },
    panic_title: "OtterSwiss — अप्रत्याशित त्रुटि",
    panic_intro: "अप्रत्याशित त्रुटि के कारण OtterSwiss बंद हो गया:",
    panic_unknown: "अज्ञात त्रुटि",
    download_and_install: "डाउनलोड और इंस्टॉल करें",
    release_notes: "रिलीज़ नोट्स:",
    update_available_v: |a0| format!("अपडेट उपलब्ध: v{a0}"),
    current_version_v_new_version: |pkg_ver, a1| {
        format!("वर्तमान संस्करण: v{pkg_ver} → नया संस्करण: v{a1}")
    },
    downloading: |a0| format!("डाउनलोड हो रहा है {a0}%…"),
    installing_dep: |dep_id| format!("'{dep_id}' इंस्टॉल हो रहा है…"),
    dep_installed: |dep_id| format!("'{dep_id}' इंस्टॉल हो गया।"),
    queue_apps: |apps| format!("कतार: {apps}…"),
    standard_mode: "मानक मोड",
    standard_mode_hint: "सिस्टम बदलने वाले कार्यों (ऑप्टिमाइज़र, Debloater, DNS, ड्राइवर, स्टोर, स्टार्टअप) और कुछ सफ़ाई के लिए प्रशासक अनुमति आवश्यक है।",
    relaunch_as_admin: "प्रशासक के रूप में फिर खोलें",
    navigation: "अनुभाग",
    page_labels: [
        "होम",
        "क्लीनर",
        "Debloater",
        "DNS",
        "ड्राइवर",
        "आर्काइव",
        "टूल व स्टोर",
        "अनइंस्टॉलर",
        "स्टार्टअप",
        "स्थान",
        "मॉनिटर",
        "हार्डवेयर",
        "सेंसर",
    ],
    page_descriptions: [
        "सिस्टम सारांश और पुनर्स्थापना बैकअप के साथ ऑप्टिमाइज़ेशन।",
        "अस्थायी फ़ाइलें, कैश और रीसायकल बिन हटाकर स्थान खाली करें।",
        "पहले से इंस्टॉल ऐप्स हटाएँ और विज्ञापन व टेलीमेट्री बंद करें।",
        "अपने नेटवर्क एडेप्टर के DNS सर्वर मापें और बदलें।",
        "अपने डिवाइस देखें और अपडेटेड ड्राइवर खोजें।",
        "ZIP, 7Z और TAR.GZ फ़ाइलें संपीड़ित और निष्कर्षित करें।",
        "ऐप्स, रनटाइम और फ़ाइल एक्सप्लोरर कॉन्टेक्स्ट मेनू इंस्टॉल करें।",
        "प्रोग्राम अनइंस्टॉल करें और बचे हुए अवशेष हटाएँ।",
        "प्रबंधित करें कि कौन से ऐप्स, कार्य और सेवाएँ Windows के साथ शुरू होती हैं।",
        "डिस्क स्थान उपयोग का विश्लेषण करें और सुरक्षित रूप से डुप्लिकेट खोजें।",
        "रीयल-टाइम में सिस्टम प्रदर्शन और सक्रिय नेटवर्क कनेक्शन देखें।",
        "विस्तृत पीसी विनिर्देश और S.M.A.R.T./NVMe स्टोरेज स्वास्थ्य।",
        "CPU और GPU का लाइव तापमान।",
    ],
    quick_search: "त्वरित खोज",
    quick_search_placeholder: "अनुभाग या टूल खोजें…",
    quick_search_empty: "कोई परिणाम नहीं मिला।",
    quick_search_hint: "↑↓ नेविगेट · Enter खोलें · Esc बंद करें",
    quick_search_open_aria: "त्वरित खोज खोलें (Ctrl+K)",
};

#[cfg(test)]
mod tests {
    use super::*;

    /// Ningún texto vacío en ningún idioma.
    #[test]
    fn textos_completos() {
        for s in [&ES, &EN, &PT, &FR, &DE, &IT, &JA, &ZH, &LT, &HI] {
            for f in [
                s.download_and_install,
                s.release_notes,
                s.window_title,
                s.window_title_archiver,
                s.webview2_title,
                s.webview2_ask,
                s.webview2_not_detected,
                s.panic_title,
                s.panic_intro,
                s.panic_unknown,
                s.standard_mode,
                s.standard_mode_hint,
                s.relaunch_as_admin,
                s.navigation,
                s.quick_search,
                s.quick_search_placeholder,
                s.quick_search_empty,
                s.quick_search_hint,
                s.quick_search_open_aria,
            ]
            .into_iter()
            .chain(s.page_labels)
            .chain(s.page_descriptions)
            {
                assert!(!f.trim().is_empty());
            }
        }
    }
}
