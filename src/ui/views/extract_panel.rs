//! Ventana satélite flotante de Dioxus 0.7 para extraer un rango de audio a FLAC.

use dioxus::prelude::*;

use crate::core::cli::CliCommand;
use crate::core::player::ipc::{PipeCommand, send_pipe_message};
use crate::ui::components::{StatusBanner, Tone};
use crate::ui::document::sync_document_attrs;
use crate::ui::i18n::{Lang, strings};
use crate::ui::theme::Theme;

fn format_mmss(secs: f64) -> String {
    let total = secs.max(0.0).round() as u64;
    let mins = total / 60;
    let rem = total % 60;
    format!("{mins:02}:{rem:02}")
}

fn format_est_flac(secs: f64) -> String {
    // PCM estéreo 48 kHz 16-bit = 192 KB/s; FLAC suele comprimir al 40%-70%.
    let pcm_mb = (secs.max(0.0) * 192_000.0) / (1024.0 * 1024.0);
    let min_mb = pcm_mb * 0.40;
    let max_mb = pcm_mb * 0.70;
    format!("~{min_mb:.1} – {max_mb:.1} MB")
}

#[component]
pub fn ExtractPanelView() -> Element {
    let cmd = use_context::<CliCommand>();
    let (pipe_name, video_name, total_secs) = match cmd {
        CliCommand::ExtractPanel {
            pipe,
            video,
            duration_ms,
        } => {
            let file = video
                .as_ref()
                .and_then(|p| p.file_name())
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            let secs = (duration_ms as f64 / 1000.0).max(1.0);
            (pipe, file, secs)
        }
        _ => (None, String::new(), 60.0),
    };

    let lang = use_signal(Lang::load_persisted);
    let theme = use_signal(Theme::load_persisted);
    let txt = strings(lang.read().is_en()).multimedia;
    let theme_css = theme.read().css_name();

    use_effect(move || {
        sync_document_attrs(theme.read().css_name(), lang.read().html_code());
    });

    let mut start_sec = use_signal(|| 0.0f64);
    let mut end_sec = use_signal(move || total_secs);
    let mut status = use_signal(|| None::<(String, Tone)>);

    let s_val = *start_sec.read();
    let e_val = *end_sec.read();
    let s_str = format_mmss(s_val);
    let e_str = format_mmss(e_val);
    let s_raw = format!("{s_val:.1}");
    let e_raw = format!("{e_val:.1}");
    let total_raw = format!("{total_secs:.1}");
    let est_str = format_est_flac((e_val - s_val).max(0.0));
    let pipe_send = pipe_name;

    rsx! {
        div {
            class: "extract-shell",
            "data-theme": "{theme_css}",
            div { class: "row-between",
                span { class: "eq-title", "{txt.extract_title}" }
                if !video_name.is_empty() {
                    span { class: "player-file-pill mono", "{video_name}" }
                }
            }

            if let Some((msg, tone)) = status.read().as_ref() {
                StatusBanner { tone: *tone, text: msg.clone() }
            }

            div { class: "extract-card",
                div { class: "extract-row text-xs",
                    span { class: "text-muted", "{txt.start_lbl}" }
                    input {
                        class: "extract-slider",
                        r#type: "range",
                        min: "0",
                        max: "{total_raw}",
                        step: "0.5",
                        value: "{s_raw}",
                        oninput: move |ev| {
                            let v = ev.value().parse::<f64>().unwrap_or(0.0).clamp(0.0, total_secs);
                            let current_end = *end_sec.peek();
                            start_sec.set(v.min((current_end - 0.5).max(0.0)));
                        },
                    }
                    span { class: "mono", "{s_str}" }
                }

                div { class: "extract-row text-xs",
                    span { class: "text-muted", "{txt.end_lbl}" }
                    input {
                        class: "extract-slider",
                        r#type: "range",
                        min: "0",
                        max: "{total_raw}",
                        step: "0.5",
                        value: "{e_raw}",
                        oninput: move |ev| {
                            let v = ev.value().parse::<f64>().unwrap_or(total_secs).clamp(0.0, total_secs);
                            let current_start = *start_sec.peek();
                            end_sec.set(v.max((current_start + 0.5).min(total_secs)));
                        },
                    }
                    span { class: "mono", "{e_str}" }
                }

                div { class: "row-between text-xs text-muted",
                    span { "{txt.est_lbl}" }
                    span { class: "mono", "{est_str}" }
                }
            }

            div { class: "row-between",
                span {}
                button {
                    class: "btn btn-sm btn-primary",
                    onclick: move |_| {
                        let Some(ref pipe) = pipe_send else {
                            status.set(Some((txt.no_pipe.to_string(), Tone::Danger)));
                            return;
                        };
                        let msg = PipeCommand::Extract {
                            start: *start_sec.peek(),
                            end: *end_sec.peek(),
                        };
                        match send_pipe_message(pipe, &msg) {
                            Ok(()) => status.set(Some((txt.sent_ok.to_string(), Tone::Success))),
                            Err(e) => status.set(Some((e, Tone::Danger))),
                        }
                    },
                    "{txt.action_btn}"
                }
            }
        }
    }
}
