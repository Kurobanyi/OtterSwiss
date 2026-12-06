//! Ventana satélite independiente del Visor y Editor 3D WebGL2 (`.obj`, `.stl`, `.glb`, `.gltf`).

use std::path::PathBuf;

use base64::{Engine as _, engine::general_purpose::STANDARD};
use dioxus::desktop::use_window;
use dioxus::prelude::*;

use crate::core::viewer3d::{self, Axis3D, Mesh3D};
use crate::ui::components::{StatusBanner, Tone};
use crate::ui::document::sync_document_attrs;
use crate::ui::i18n::{Lang, strings};
use crate::ui::theme::Theme;

const MATERIAL_COLORS: [(&str, [f32; 3]); 5] = [
    ("Azul", [0.24, 0.56, 0.92]),
    ("Oro", [0.95, 0.76, 0.28]),
    ("Plata", [0.76, 0.80, 0.86]),
    ("Esmeralda", [0.26, 0.78, 0.56]),
    ("Coral", [0.92, 0.42, 0.48]),
];

#[component]
pub fn Viewer3DPanelView() -> Element {
    let initial_path = use_context::<Option<PathBuf>>();
    let desktop = use_window();
    let lang = use_signal(Lang::load_persisted);
    let theme = use_hook(Theme::load_persisted);
    let en = lang.read().is_en();
    let txt = strings(en).tools;

    let mesh_state = use_signal(|| Option::<Mesh3D>::None);
    let original_mesh = use_signal(|| Option::<Mesh3D>::None);
    let current_path = use_signal(|| Option::<PathBuf>::None);
    let mut status_msg = use_signal(|| Option::<(String, Tone)>::None);
    let mut render_mode = use_signal(|| 0u8);
    let mut auto_rotate = use_signal(|| true);
    let mut show_grid = use_signal(|| true);
    let mut color_idx = use_signal(|| 0usize);

    use_effect(move || {
        sync_document_attrs(theme.css_name(), lang.read().html_code());
    });

    let logo_data_uri = use_hook(|| {
        format!(
            "data:image/png;base64,{}",
            STANDARD.encode(include_bytes!("../../../assets/brand/icon-64.png"))
        )
    });

    use_hook(move || {
        if let Some(p) = initial_path {
            spawn_load_mesh(p, mesh_state, original_mesh, current_path, status_msg);
        }
    });

    let on_open = move |_| {
        if let Some(path) = rfd::FileDialog::new()
            .add_filter("3D Models", &["obj", "stl", "glb", "gltf"])
            .pick_file()
        {
            spawn_load_mesh(path, mesh_state, original_mesh, current_path, status_msg);
        }
    };

    let on_save = move |_| {
        let Some(mesh) = mesh_state.read().clone() else {
            return;
        };
        let direct_dest = current_path.read().clone().filter(|p| {
            p.extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| e.eq_ignore_ascii_case("obj") || e.eq_ignore_ascii_case("stl"))
        });
        let dest = direct_dest.or_else(|| {
            rfd::FileDialog::new()
                .add_filter("Binary STL", &["stl"])
                .add_filter("Wavefront OBJ", &["obj"])
                .set_file_name(format!("edited_{}.stl", mesh.name))
                .save_file()
        });
        if let Some(dest) = dest {
            spawn(async move {
                let dest_label = dest.display().to_string();
                let res =
                    tokio::task::spawn_blocking(move || viewer3d::export_mesh(&mesh, &dest)).await;
                match res {
                    Ok(Ok(())) => {
                        status_msg.set(Some((format!("Guardado: {dest_label}"), Tone::Success)))
                    }
                    Ok(Err(e)) => status_msg.set(Some((e.to_string(), Tone::Danger))),
                    Err(e) => status_msg.set(Some((e.to_string(), Tone::Danger))),
                }
            });
        }
    };

    let on_export = move |_| {
        let Some(mesh) = mesh_state.read().clone() else {
            return;
        };
        if let Some(dest) = rfd::FileDialog::new()
            .add_filter("Wavefront OBJ", &["obj"])
            .add_filter("Binary STL", &["stl"])
            .set_file_name(format!("edited_{}", mesh.name))
            .save_file()
        {
            spawn(async move {
                let dest_label = dest.display().to_string();
                let res =
                    tokio::task::spawn_blocking(move || viewer3d::export_mesh(&mesh, &dest)).await;
                match res {
                    Ok(Ok(())) => {
                        status_msg.set(Some((format!("Exportado: {dest_label}"), Tone::Success)))
                    }
                    Ok(Err(e)) => status_msg.set(Some((e.to_string(), Tone::Danger))),
                    Err(e) => status_msg.set(Some((e.to_string(), Tone::Danger))),
                }
            });
        }
    };

    let apply_edit = move |op: fn(&mut Mesh3D)| {
        let mut guard = mesh_state;
        if let Some(ref mut m) = *guard.write() {
            op(m);
            push_mesh_to_webgl(m);
        }
    };

    let (win_drag, win_drag_strip, win_min, win_max, win_close) = (
        desktop.clone(),
        desktop.clone(),
        desktop.clone(),
        desktop.clone(),
        desktop,
    );

    let has_mesh = mesh_state.read().is_some();
    let badge_info = mesh_state
        .read()
        .as_ref()
        .map(|m| (m.name.clone(), m.format, m.vertex_count, m.triangle_count));

    rsx! {
        div {
            class: "app-root-frameless mini-window",
            "data-theme": "{theme.css_name()}",
            header { class: "top-titlebar",
                div {
                    class: "top-brand",
                    onmousedown: move |_| { win_drag.drag(); },
                    img { class: "brand-icon", src: "{logo_data_uri}", alt: "OtterSwiss" }
                    span { class: "top-title fw-semibold", "{txt.viewer3d_title}" }
                }
                div {
                    class: "titlebar-drag",
                    onmousedown: move |_| { win_drag_strip.drag(); },
                }
                div { class: "top-controls",
                    button {
                        class: "win-btn",
                        title: strings(en).minimize,
                        onclick: move |_| { win_min.set_minimized(true); },
                        "\u{E921}"
                    }
                    button {
                        class: "win-btn",
                        title: strings(en).maximize,
                        onclick: move |_| { win_max.toggle_maximized(); },
                        "\u{E922}"
                    }
                    button {
                        class: "win-btn win-close-btn",
                        title: strings(en).close,
                        onclick: move |_| { win_close.close(); },
                        "\u{E8BB}"
                    }
                }
            }
            div { class: "content-body viewer3d-window-body",
                // Barra superior: Archivo + Info
                div { class: "row-between wrap gap-2",
                    div { class: "row gap-2 wrap",
                        button { class: "btn btn-sm btn-primary", onclick: on_open, "{txt.viewer3d_open}" }
                        button {
                            class: "btn btn-sm btn-primary",
                            disabled: !has_mesh,
                            onclick: on_save,
                            "Guardar"
                        }
                        button {
                            class: "btn btn-sm",
                            disabled: !has_mesh,
                            onclick: on_export,
                            "Guardar como…"
                        }
                        button {
                            class: "btn btn-sm",
                            disabled: !has_mesh,
                            onclick: move |_| {
                                if let Some(orig) = original_mesh.read().clone() {
                                    push_mesh_to_webgl(&orig);
                                    let mut m = mesh_state;
                                    m.set(Some(orig));
                                }
                            },
                            "Original"
                        }
                    }
                    if let Some((name, fmt, verts, tris)) = badge_info {
                        span { class: "badge badge-info mono", "{fmt} · {name} · {verts} v / {tris} Δ" }
                    }
                }

                // Barra de visualización y cámaras
                div { class: "row-between wrap gap-2",
                    div { class: "arc-segmented", role: "group",
                        for (mode_id, label) in [(0u8, "Sólido"), (1, "Alambre"), (2, "Normales"), (3, "Rayos X")] {
                            button {
                                key: "{label}",
                                class: "btn btn-sm",
                                "aria-pressed": if *render_mode.read() == mode_id { "true" } else { "false" },
                                onclick: move |_| {
                                    render_mode.set(mode_id);
                                    let _ = document::eval(&format!(
                                        "if (window.osViewer3D) window.osViewer3D.setRenderMode({mode_id});"
                                    ));
                                },
                                "{label}"
                            }
                        }
                    }
                    div { class: "row gap-1 wrap",
                        button {
                            class: "btn btn-sm",
                            "aria-pressed": if *show_grid.read() { "true" } else { "false" },
                            onclick: move |_| {
                                let next = !*show_grid.peek();
                                show_grid.set(next);
                                let _ = document::eval(&format!(
                                    "if (window.osViewer3D) window.osViewer3D.setGrid({next});"
                                ));
                            },
                            "Grid"
                        }
                        button {
                            class: "btn btn-sm",
                            "aria-pressed": if *auto_rotate.read() { "true" } else { "false" },
                            onclick: move |_| {
                                let next = !*auto_rotate.peek();
                                auto_rotate.set(next);
                                let _ = document::eval(&format!(
                                    "if (window.osViewer3D) window.osViewer3D.setAutoRotate({next});"
                                ));
                            },
                            "{txt.viewer3d_autorotate}"
                        }
                        button {
                            class: "btn btn-sm",
                            onclick: move |_| {
                                let next = (*color_idx.peek() + 1) % MATERIAL_COLORS.len();
                                color_idx.set(next);
                                let [r, g, b] = MATERIAL_COLORS[next].1;
                                let _ = document::eval(&format!(
                                    "if (window.osViewer3D) window.osViewer3D.setColor({r}, {g}, {b});"
                                ));
                            },
                            "Color: {MATERIAL_COLORS[*color_idx.read()].0}"
                        }
                        for (lbl, y, p) in [("Frente", 0.0f32, 0.0f32), ("Arriba", 0.0, 1.45), ("Lateral", 1.57, 0.0), ("Iso", 0.65, 0.4)] {
                            button {
                                key: "{lbl}",
                                class: "btn btn-sm",
                                onclick: move |_| {
                                    auto_rotate.set(false);
                                    let _ = document::eval(&format!(
                                        "if (window.osViewer3D) window.osViewer3D.setView({y}, {p}, 3.2);"
                                    ));
                                },
                                "{lbl}"
                            }
                        }
                    }
                }

                // Canvas WebGL2
                canvas { id: "os-viewer3d-canvas", class: "viewer3d-canvas viewer3d-canvas-window" }

                // Barra de herramientas de edición de malla
                div { class: "row-between wrap gap-2",
                    div { class: "row gap-1 wrap",
                        button {
                            class: "btn btn-sm",
                            disabled: !has_mesh,
                            onclick: move |_| apply_edit(|m| viewer3d::rotate_mesh_90(m, Axis3D::X)),
                            "Rotar X 90°"
                        }
                        button {
                            class: "btn btn-sm",
                            disabled: !has_mesh,
                            onclick: move |_| apply_edit(|m| viewer3d::rotate_mesh_90(m, Axis3D::Y)),
                            "Rotar Y 90°"
                        }
                        button {
                            class: "btn btn-sm",
                            disabled: !has_mesh,
                            onclick: move |_| apply_edit(|m| viewer3d::rotate_mesh_90(m, Axis3D::Z)),
                            "Rotar Z 90°"
                        }
                        button {
                            class: "btn btn-sm",
                            disabled: !has_mesh,
                            onclick: move |_| apply_edit(|m| viewer3d::flip_mesh(m, Axis3D::X)),
                            "Espejo X"
                        }
                        button {
                            class: "btn btn-sm",
                            disabled: !has_mesh,
                            onclick: move |_| apply_edit(viewer3d::invert_normals),
                            "Invertir normales"
                        }
                        button {
                            class: "btn btn-sm",
                            disabled: !has_mesh,
                            onclick: move |_| apply_edit(|m| viewer3d::scale_mesh(m, 0.75)),
                            "Escala −"
                        }
                        button {
                            class: "btn btn-sm",
                            disabled: !has_mesh,
                            onclick: move |_| apply_edit(|m| viewer3d::scale_mesh(m, 1.25)),
                            "Escala +"
                        }
                        button {
                            class: "btn btn-sm",
                            disabled: !has_mesh,
                            onclick: move |_| apply_edit(viewer3d::center_and_ground),
                            "Apoyar en suelo"
                        }
                    }
                }

                if !has_mesh {
                    p { class: "text-xs text-muted", "{txt.viewer3d_empty}" }
                }
                if let Some((msg, tone)) = status_msg.read().clone() {
                    StatusBanner { text: msg, tone: tone }
                }
            }
        }
    }
}

fn push_mesh_to_webgl(mesh: &Mesh3D) {
    let pos_json = serde_json::to_string(&mesh.positions).unwrap_or_default();
    let norm_json = serde_json::to_string(&mesh.normals).unwrap_or_default();
    let script = format!("if (window.osViewer3D) window.osViewer3D.load({pos_json}, {norm_json});");
    let _ = document::eval(&script);
}

fn spawn_load_mesh(
    path: PathBuf,
    mut mesh_state: Signal<Option<Mesh3D>>,
    mut original_mesh: Signal<Option<Mesh3D>>,
    mut current_path: Signal<Option<PathBuf>>,
    mut status_msg: Signal<Option<(String, Tone)>>,
) {
    status_msg.set(None);
    spawn(async move {
        let loaded_path = path.clone();
        let res = tokio::task::spawn_blocking(move || viewer3d::load_mesh(&path)).await;
        match res {
            Ok(Ok(mesh)) => {
                push_mesh_to_webgl(&mesh);
                current_path.set(Some(loaded_path));
                original_mesh.set(Some(mesh.clone()));
                mesh_state.set(Some(mesh));
            }
            Ok(Err(e)) => status_msg.set(Some((e.to_string(), Tone::Danger))),
            Err(e) => status_msg.set(Some((e.to_string(), Tone::Danger))),
        }
    });
}
