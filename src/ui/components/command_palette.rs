//! Buscador global (Ctrl+K) para saltar a cualquier sección o herramienta.

use dioxus::prelude::*;

use crate::core::sys_tools::open_external_url;
use crate::ui::app::ActiveTab;
use crate::ui::components::Modal;
use crate::ui::i18n::Lang;

pub const OTTER_SOLUTIONS_URL: &str = "https://ottersolutions.kitkatpelusa.workers.dev";
pub const OTTER_HTML_URL: &str = "https://ottersolutions.kitkatpelusa.workers.dev/#app-OtterHTML";
pub const OTTER_OFFICE_URL: &str =
    "https://ottersolutions.kitkatpelusa.workers.dev/#app-OtterOffice";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PaletteEntry {
    pub tab: ActiveTab,
    pub icon: &'static str,
    pub label: &'static str,
    pub description: &'static str,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PaletteAction {
    Tab(ActiveTab),
    ExternalUrl(&'static str),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PaletteItem {
    pub key: String,
    pub action: PaletteAction,
    pub icon: &'static str,
    pub label: &'static str,
    pub description: &'static str,
}

/// Normaliza texto a minúsculas sin tildes ni diacríticos comunes (sin crates externos).
pub fn normalize_search(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars().flat_map(char::to_lowercase) {
        let mapped = match ch {
            'á' | 'à' | 'â' | 'ä' | 'ã' | 'å' | 'ā' | 'ă' | 'ą' => 'a',
            'é' | 'è' | 'ê' | 'ë' | 'ē' | 'ĕ' | 'ė' | 'ę' | 'ě' => 'e',
            'í' | 'ì' | 'î' | 'ï' | 'ĩ' | 'ī' | 'ĭ' | 'į' => 'i',
            'ó' | 'ò' | 'ô' | 'ö' | 'õ' | 'ø' | 'ō' | 'ŏ' | 'ő' => 'o',
            'ú' | 'ù' | 'û' | 'ü' | 'ũ' | 'ū' | 'ŭ' | 'ů' | 'ű' | 'ų' => 'u',
            'ñ' | 'ń' | 'ņ' | 'ň' => 'n',
            'ç' | 'ć' | 'ĉ' | 'ċ' | 'č' => 'c',
            'ý' | 'ÿ' | 'ŷ' => 'y',
            'ß' => {
                out.push_str("ss");
                continue;
            }
            c if ('\u{0300}'..='\u{036f}').contains(&c) => continue,
            c => c,
        };
        out.push(mapped);
    }
    out
}

fn tab_keywords(tab: ActiveTab) -> &'static str {
    match tab {
        ActiveTab::Dashboard => "inicio home resumen dashboard optimizar respaldo revertir",
        ActiveTab::Cleaner => {
            "limpiador cleaner temporales temp shaders directx nvidia amd papelera recycle winsxs dism cache"
        }
        ActiveTab::Debloater => {
            "debloater bloatware anuncios telemetria privacidad apps preinstaladas"
        }
        ActiveTab::Dns => "dns ping doh latencia adaptadores red servidores",
        ActiveTab::Drivers => "drivers controladores dispositivos actualizar",
        ActiveTab::Archiver => "archivos archiver comprimir extraer zip 7z tar gz",
        ActiveTab::Tools => {
            "herramientas tools store tienda sfc dism restauracion winsock hash visor 3d stl obj glb gltf winget perfiles profiles rapido quick energia power equilibrado balanced rendimiento performance historial history deshacer undo informe report json html bateria battery"
        }
        ActiveTab::Uninstaller => "desinstalador uninstaller programas residuos borrar",
        ActiveTab::Startup => "arranque startup inicio tareas servicios windows",
        ActiveTab::Analyzer => "espacio space disco analizador duplicados reciclar",
        ActiveTab::Monitor => "monitor procesos firewall red tcp rendimiento conexiones",
        ActiveTab::Hardware => {
            "hardware smart nvme especificaciones equipo cpu gpu ram disco salud"
        }
        ActiveTab::Sensors => "sensores sensors temperatura temperaturas cpu gpu tiempo real",
        ActiveTab::Settings => {
            "tema idioma ajustes configuracion settings apariencia navegacion privacidad store"
        }
    }
}

/// Devuelve las 14 secciones filtradas por nombre traducido, descripción traducida y palabras clave.
/// Con consulta vacía devuelve las 14 sin duplicados.
pub fn filter_palette_entries(query: &str, lang: Lang) -> Vec<PaletteEntry> {
    let norm_query = normalize_search(query.trim());
    let terms: Vec<&str> = norm_query.split_whitespace().collect();

    ActiveTab::ALL
        .into_iter()
        .chain(std::iter::once(ActiveTab::Settings))
        .filter_map(|tab| {
            let label = tab.label_for(lang);
            let description = tab.description_for(lang);
            let matches = if terms.is_empty() {
                true
            } else {
                let haystack = format!(
                    "{} {} {}",
                    normalize_search(label),
                    normalize_search(description),
                    tab_keywords(tab)
                );
                terms.iter().all(|term| haystack.contains(term))
            };
            matches.then_some(PaletteEntry {
                tab,
                icon: tab.icon(),
                label,
                description,
            })
        })
        .collect()
}

/// Devuelve las entradas rápidas del ecosistema Otter (OtterSolutions, OtterHTML y OtterOffice)
/// filtradas por consulta, etiqueta, descripción y palabras clave.
pub fn filter_suite_entries(query: &str, lang: Lang) -> Vec<PaletteItem> {
    let norm_query = normalize_search(query.trim());
    let terms: Vec<&str> = norm_query.split_whitespace().collect();
    let txt = &lang.t().shell;

    let suite = [
        (
            "suite-ottersolutions",
            OTTER_SOLUTIONS_URL,
            "\u{E774}",
            txt.suite_portal_label,
            txt.suite_portal_desc,
            "ottersolutions suite otter portal web sitio oficial descargas downloads",
        ),
        (
            "suite-otterhtml",
            OTTER_HTML_URL,
            "\u{E943}",
            txt.suite_html_label,
            txt.suite_html_desc,
            "otterhtml html css js web aprender suite otter descargas downloads ottersolutions",
        ),
        (
            "suite-otteroffice",
            OTTER_OFFICE_URL,
            "\u{E8A5}",
            txt.suite_office_label,
            txt.suite_office_desc,
            "otteroffice office bi excel sql datos suite otter descargas downloads ottersolutions",
        ),
    ];

    suite
        .into_iter()
        .filter_map(|(key, url, icon, label, description, keywords)| {
            let matches = if terms.is_empty() {
                true
            } else {
                let haystack = format!(
                    "{} {} {}",
                    normalize_search(label),
                    normalize_search(description),
                    keywords
                );
                terms.iter().all(|term| haystack.contains(term))
            };
            matches.then_some(PaletteItem {
                key: key.to_string(),
                action: PaletteAction::ExternalUrl(url),
                icon,
                label,
                description,
            })
        })
        .collect()
}

#[component]
pub fn CommandPalette(on_select: EventHandler<ActiveTab>, on_close: EventHandler<()>) -> Element {
    let lang = *use_context::<Signal<Lang>>().read();
    let txt = &lang.t().shell;
    let mut query = use_signal(String::new);
    let mut selected_idx = use_signal(|| 0usize);

    let q = query.read();
    let mut items: Vec<PaletteItem> = filter_palette_entries(&q, lang)
        .into_iter()
        .map(|entry| PaletteItem {
            key: format!("{:?}", entry.tab),
            action: PaletteAction::Tab(entry.tab),
            icon: entry.icon,
            label: entry.label,
            description: entry.description,
        })
        .collect();
    items.extend(filter_suite_entries(&q, lang));
    drop(q);

    let count = items.len();
    let active_idx = if count == 0 {
        0
    } else {
        (*selected_idx.read()).min(count - 1)
    };
    let items_for_keys = items.clone();

    rsx! {
        Modal {
            title: txt.quick_search.to_string(),
            subtitle: None,
            wide: true,
            on_close: move |_| on_close.call(()),
            div { class: "palette-body",
                div { class: "palette-search-row",
                    span { class: "fluent-icon palette-search-icon", "aria-hidden": "true", "\u{E721}" }
                    input {
                        class: "palette-input",
                        r#type: "search",
                        placeholder: "{txt.quick_search_placeholder}",
                        "aria-label": "{txt.quick_search_placeholder}",
                        value: "{query}",
                        onmounted: move |evt: MountedEvent| async move {
                            let _ = evt.set_focus(true).await;
                        },
                        oninput: move |evt| {
                            query.set(evt.value());
                            selected_idx.set(0);
                        },
                        onkeydown: move |evt: KeyboardEvent| match evt.key() {
                            Key::ArrowDown => {
                                evt.prevent_default();
                                if !items_for_keys.is_empty() {
                                    let next = (*selected_idx.peek() + 1) % items_for_keys.len();
                                    selected_idx.set(next);
                                }
                            }
                            Key::ArrowUp => {
                                evt.prevent_default();
                                if !items_for_keys.is_empty() {
                                    let cur = (*selected_idx.peek()).min(items_for_keys.len() - 1);
                                    let prev = if cur == 0 {
                                        items_for_keys.len() - 1
                                    } else {
                                        cur - 1
                                    };
                                    selected_idx.set(prev);
                                }
                            }
                            Key::Enter => {
                                evt.prevent_default();
                                let idx = (*selected_idx.peek())
                                    .min(items_for_keys.len().saturating_sub(1));
                                if let Some(item) = items_for_keys.get(idx) {
                                    match item.action {
                                        PaletteAction::Tab(tab) => on_select.call(tab),
                                        PaletteAction::ExternalUrl(url) => open_external_url(url),
                                    }
                                    on_close.call(());
                                }
                            }
                            _ => {}
                        },
                    }
                }
                if items.is_empty() {
                    p { class: "palette-empty", "{txt.quick_search_empty}" }
                } else {
                    div {
                        class: "palette-list",
                        role: "listbox",
                        "aria-label": "{txt.quick_search}",
                        for (idx, item) in items.into_iter().enumerate() {
                            {
                                let is_active = idx == active_idx;
                                let action = item.action;
                                rsx! {
                                    button {
                                        key: "{item.key}",
                                        class: "palette-item",
                                        role: "option",
                                        "aria-selected": if is_active { "true" } else { "false" },
                                        "data-active": if is_active { "true" } else { "false" },
                                        onmouseenter: move |_| selected_idx.set(idx),
                                        onclick: move |_| {
                                            match action {
                                                PaletteAction::Tab(tab) => on_select.call(tab),
                                                PaletteAction::ExternalUrl(url) => open_external_url(url),
                                            }
                                            on_close.call(());
                                        },
                                        span { class: "fluent-icon palette-item-icon", "aria-hidden": "true", "{item.icon}" }
                                        span { class: "palette-item-text",
                                            span { class: "palette-item-label", "{item.label}" }
                                            span { class: "palette-item-desc", "{item.description}" }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                div { class: "palette-footer",
                    span { class: "palette-hint", "{txt.quick_search_hint}" }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    #[test]
    fn consulta_vacia_devuelve_catorce_variantes_unicas() {
        let entries = filter_palette_entries("", Lang::Es);
        assert_eq!(entries.len(), 14);
        let unique: HashSet<ActiveTab> = entries.iter().map(|e| e.tab).collect();
        assert_eq!(unique.len(), 14);
        assert!(unique.contains(&ActiveTab::Settings));
    }

    #[test]
    fn palabras_clave_apuntan_a_su_pestana() {
        assert!(
            filter_palette_entries("sfc", Lang::Es)
                .iter()
                .any(|e| e.tab == ActiveTab::Tools)
        );
        assert!(
            filter_palette_entries("temporales", Lang::Es)
                .iter()
                .any(|e| e.tab == ActiveTab::Cleaner)
        );
        assert!(
            filter_palette_entries("ping", Lang::Es)
                .iter()
                .any(|e| e.tab == ActiveTab::Dns)
        );
    }

    #[test]
    fn ignora_mayusculas_y_tildes() {
        assert_eq!(normalize_search("ÁREA"), "area");
        assert_eq!(normalize_search("diagnóstico"), "diagnostico");
        assert!(
            filter_palette_entries("CONFIGURACIÓN", Lang::Es)
                .iter()
                .any(|e| e.tab == ActiveTab::Settings)
        );
        assert!(
            filter_palette_entries("RESTAURACIÓN", Lang::Es)
                .iter()
                .any(|e| e.tab == ActiveTab::Tools)
        );
    }

    #[test]
    fn consulta_inexistente_devuelve_vacio() {
        assert!(filter_palette_entries("zzxxyy-no-existe-999", Lang::Es).is_empty());
        assert!(filter_suite_entries("zzxxyy-no-existe-999", Lang::Es).is_empty());
    }

    #[test]
    fn hub_suite_otter_devuelve_y_filtra_tres_enlaces() {
        let all = filter_suite_entries("", Lang::Es);
        assert_eq!(all.len(), 3);
        let urls: HashSet<PaletteAction> = all.iter().map(|item| item.action).collect();
        assert!(urls.contains(&PaletteAction::ExternalUrl(OTTER_SOLUTIONS_URL)));
        assert!(urls.contains(&PaletteAction::ExternalUrl(OTTER_HTML_URL)));
        assert!(urls.contains(&PaletteAction::ExternalUrl(OTTER_OFFICE_URL)));
        assert!(
            filter_suite_entries("otterhtml", Lang::En)
                .iter()
                .any(|item| item.action == PaletteAction::ExternalUrl(OTTER_HTML_URL))
        );
        assert!(
            filter_suite_entries("otteroffice", Lang::En)
                .iter()
                .any(|item| item.action == PaletteAction::ExternalUrl(OTTER_OFFICE_URL))
        );
    }
}
