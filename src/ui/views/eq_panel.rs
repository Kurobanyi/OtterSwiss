//! Ventana satélite flotante de Dioxus 0.7 para el ecualizador vertical de 10 bandas en vivo.

use dioxus::prelude::*;

use crate::core::cli::CliCommand;
use crate::core::player::ipc::{PipeCommand, load_eq_profile, save_eq_profile, send_pipe_message};
use crate::ui::components::{StatusBanner, Tone};
use crate::ui::i18n::Lang;
use crate::ui::theme::Theme;

const BAND_LABELS: [&str; 10] = [
    "31", "63", "125", "250", "500", "1k", "2k", "4k", "8k", "16k",
];

const PRESET_FLAT: [f32; 10] = [0.0; 10];
const PRESET_BASS: [f32; 10] = [6.0, 5.0, 3.5, 1.5, 0.0, 0.0, 0.0, 1.0, 1.5, 2.0];
const PRESET_CINEMA: [f32; 10] = [4.5, 3.5, 1.5, 0.0, -1.0, 1.5, 3.0, 2.5, 3.5, 4.0];
const PRESET_VOICE: [f32; 10] = [-4.0, -2.5, 0.0, 2.0, 4.0, 5.0, 4.0, 2.0, 0.0, -2.0];

struct EqTexts {
    title: &'static str,
    preset_flat: &'static str,
    preset_bass: &'static str,
    preset_cinema: &'static str,
    preset_voice: &'static str,
}

impl EqTexts {
    fn for_lang(is_english: bool) -> &'static Self {
        match is_english {
            true => &EN,
            false => &ES,
        }
    }
}

static ES: EqTexts = EqTexts {
    title: "Ecualizador",
    preset_flat: "Plano",
    preset_bass: "Bass",
    preset_cinema: "Cine",
    preset_voice: "Voz",
};

static EN: EqTexts = EqTexts {
    title: "Equalizer",
    preset_flat: "Flat",
    preset_bass: "Bass",
    preset_cinema: "Cinema",
    preset_voice: "Voice",
};

fn preset_matches(a: &[f32; 10], b: &[f32; 10]) -> bool {
    a.iter().zip(b.iter()).all(|(x, y)| (x - y).abs() < 0.05)
}

fn pressed_attr(active: bool) -> &'static str {
    if active { "true" } else { "false" }
}

fn apply_eq_update(
    gains_sig: &mut Signal<[f32; 10]>,
    err_sig: &mut Signal<Option<String>>,
    pipe_name: Option<&str>,
    next: [f32; 10],
) {
    gains_sig.set(next);
    if let Err(e) = save_eq_profile(&next) {
        err_sig.set(Some(e));
        return;
    }
    if let Some(pipe) = pipe_name
        && let Err(e) = send_pipe_message(pipe, &PipeCommand::Eq { g: next })
    {
        err_sig.set(Some(e));
        return;
    }
    err_sig.set(None);
}

#[component]
pub fn EqPanelView() -> Element {
    let cmd = use_context::<CliCommand>();
    let pipe_name = match cmd {
        CliCommand::EqPanel { pipe } => pipe,
        _ => None,
    };

    let lang = use_signal(Lang::load_persisted);
    let theme = use_signal(Theme::load_persisted);
    let txt = EqTexts::for_lang(lang.read().is_en());
    let theme_css = theme.read().css_name();

    let mut gains = use_signal(load_eq_profile);
    let mut error_msg = use_signal(|| None::<String>);

    let current = *gains.read();
    let gain_labels: Vec<String> = current.iter().map(|g| format!("{g:+.1}")).collect();
    let flat_pressed = pressed_attr(preset_matches(&current, &PRESET_FLAT));
    let bass_pressed = pressed_attr(preset_matches(&current, &PRESET_BASS));
    let cinema_pressed = pressed_attr(preset_matches(&current, &PRESET_CINEMA));
    let voice_pressed = pressed_attr(preset_matches(&current, &PRESET_VOICE));

    let pipe_flat = pipe_name.clone();
    let pipe_bass = pipe_name.clone();
    let pipe_cinema = pipe_name.clone();
    let pipe_voice = pipe_name.clone();

    rsx! {
        div {
            class: "eq-shell",
            "data-theme": "{theme_css}",
            div { class: "eq-topbar",
                div { class: "eq-title-group",
                    span { class: "eq-title", "{txt.title}" }
                    span { class: "eq-range-hint", "±12 dB" }
                }
                div { class: "arc-segmented", role: "group",
                    button {
                        class: "btn btn-sm",
                        "aria-pressed": "{flat_pressed}",
                        onclick: move |_| apply_eq_update(&mut gains, &mut error_msg, pipe_flat.as_deref(), PRESET_FLAT),
                        "{txt.preset_flat}"
                    }
                    button {
                        class: "btn btn-sm",
                        "aria-pressed": "{bass_pressed}",
                        onclick: move |_| apply_eq_update(&mut gains, &mut error_msg, pipe_bass.as_deref(), PRESET_BASS),
                        "{txt.preset_bass}"
                    }
                    button {
                        class: "btn btn-sm",
                        "aria-pressed": "{cinema_pressed}",
                        onclick: move |_| apply_eq_update(&mut gains, &mut error_msg, pipe_cinema.as_deref(), PRESET_CINEMA),
                        "{txt.preset_cinema}"
                    }
                    button {
                        class: "btn btn-sm",
                        "aria-pressed": "{voice_pressed}",
                        onclick: move |_| apply_eq_update(&mut gains, &mut error_msg, pipe_voice.as_deref(), PRESET_VOICE),
                        "{txt.preset_voice}"
                    }
                }
            }

            if let Some(err) = error_msg.read().as_ref() {
                StatusBanner { tone: Tone::Danger, text: err.clone() }
            }

            div { class: "eq-rack",
                for idx in 0..10 {
                    {
                        let val_str = format!("{:.1}", current[idx]);
                        let lbl = BAND_LABELS[idx];
                        let gain_txt = gain_labels[idx].clone();
                        let active_attr = pressed_attr(current[idx].abs() >= 0.05);
                        let pipe_band = pipe_name.clone();
                        rsx! {
                            div { key: "{idx}", class: "eq-band",
                                span { class: "eq-db", "data-active": "{active_attr}", "{gain_txt}" }
                                div { class: "eq-slider-wrap",
                                    input {
                                        class: "eq-slider",
                                        r#type: "range",
                                        min: "-12",
                                        max: "12",
                                        step: "0.5",
                                        "aria-label": "{lbl} Hz",
                                        value: "{val_str}",
                                        oninput: move |ev| {
                                            let parsed = ev.value().parse::<f32>().unwrap_or(0.0).clamp(-12.0, 12.0);
                                            let mut next = *gains.peek();
                                            next[idx] = parsed;
                                            apply_eq_update(&mut gains, &mut error_msg, pipe_band.as_deref(), next);
                                        },
                                    }
                                }
                                span { class: "eq-freq", "{lbl}" }
                            }
                        }
                    }
                }
            }
        }
    }
}
