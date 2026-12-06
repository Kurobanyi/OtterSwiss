//! Vista retro inspirada en Winamp con pantalla ámbar cálido, espectro SVG y drawers acoplables.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use base64::{Engine as _, engine::general_purpose::STANDARD};
use dioxus::desktop::{DesktopContext, LogicalSize, use_window};
use dioxus::prelude::*;

use crate::core::audio::engine::{AudioAction, AudioSnapshot, spawn_audio_engine};
use crate::core::audio::playlist::{load_playlist_cache, save_playlist_cache};
use crate::ui::document::sync_document_attrs;
use crate::ui::i18n::{Lang, strings};
use crate::ui::theme::Theme;

#[derive(Debug, Clone)]
pub struct AudioLaunchContext {
    pub initial_file: Option<PathBuf>,
    pub arg_error: Option<String>,
}

const EQ_BANDS: [&str; 10] = [
    "31", "63", "125", "250", "500", "1k", "2k", "4k", "8k", "16k",
];

fn sync_window_height(desktop: &DesktopContext, eq_open: bool, pl_open: bool) {
    let h = match (eq_open, pl_open) {
        (false, false) => 226.0,
        (true, false) => 388.0,
        (false, true) => 408.0,
        (true, true) => 560.0,
    };
    desktop.set_inner_size(LogicalSize::new(540.0, h));
}

#[component]
pub fn AudioPlayerView() -> Element {
    let ctx = use_context::<AudioLaunchContext>();
    let desktop = use_window();
    let mut lang = use_signal(Lang::load_persisted);
    let theme = use_hook(Theme::load_persisted);
    let is_en = lang.read().is_en();
    let txt = strings(is_en).multimedia;

    use_effect(move || {
        sync_document_attrs(theme.css_name(), lang.read().html_code());
    });

    let logo_data_uri = use_hook(|| {
        format!(
            "data:image/png;base64,{}",
            STANDARD.encode(include_bytes!("../../../assets/brand/icon-64.png"))
        )
    });

    let playlist = use_signal(|| {
        let mut pl = load_playlist_cache();
        if let Some(ref init) = ctx.initial_file {
            pl.add_and_select(init);
            save_playlist_cache(&pl);
        }
        pl
    });

    let initial_error = ctx.arg_error.clone();
    let notice_lbl = txt.audio_notice;
    let snap_arc = use_hook(|| {
        let mut def = AudioSnapshot::default();
        if let Some(err) = initial_error {
            def.artist = notice_lbl.to_string();
            def.title = err;
        }
        Arc::new(Mutex::new(def))
    });
    let mut ui_snap = use_signal(AudioSnapshot::default);

    let mut show_eq = use_signal(|| false);
    let mut show_playlist = use_signal(|| false);
    let mut last_ended_seq = use_signal(|| 0u64);

    let bridge = use_hook(|| {
        let snap_ref = Arc::clone(&snap_arc);
        spawn_audio_engine(snap_ref).ok()
    });

    let initial_track = if ctx.initial_file.is_some() {
        playlist
            .read()
            .current_idx
            .and_then(|idx| playlist.read().tracks.get(idx).map(|t| t.path.clone()))
    } else {
        None
    };

    let bridge_init = bridge.clone();
    use_hook(move || {
        if let Some(ref path) = initial_track
            && let Some(ref b) = bridge_init
        {
            let _ = b.action_tx.send(AudioAction::PlayTrack(path.clone()));
        }
    });

    let snap_poll = Arc::clone(&snap_arc);
    let desktop_poll = desktop.clone();
    let bridge_poll = bridge.clone();
    let mut pl_poll = playlist;
    use_future(move || {
        let snap_poll = Arc::clone(&snap_poll);
        let desktop_poll = desktop_poll.clone();
        let bridge_poll = bridge_poll.clone();
        async move {
            loop {
                tokio::time::sleep(std::time::Duration::from_millis(50)).await;
                let latest = snap_poll.lock().ok().map(|g| g.clone());
                if let Some(s) = latest {
                    if s.should_close {
                        desktop_poll.close();
                        break;
                    }
                    if s.ended_seq != *last_ended_seq.peek() {
                        last_ended_seq.set(s.ended_seq);
                        let next_opt = pl_poll.read().next_index();
                        if let Some(next_idx) = next_opt {
                            pl_poll.write().current_idx = Some(next_idx);
                            let next_path =
                                pl_poll.read().tracks.get(next_idx).map(|t| t.path.clone());
                            if let Some(p) = next_path
                                && let Some(ref b) = bridge_poll
                            {
                                let _ = b.action_tx.send(AudioAction::PlayTrack(p));
                            }
                            save_playlist_cache(&pl_poll.peek());
                        }
                    }
                    ui_snap.set(s);
                }
            }
        }
    });

    let snap = ui_snap();
    let pos_str = format_mmss(snap.position_secs);
    let cur_pos = format!("{:.1}", snap.position_secs);
    let max_dur = format!("{:.1}", snap.duration_secs.max(1.0));
    let vol_str = format!("{:.0}", snap.volume);
    let bal_str = format!("{:.0}", snap.balance);
    let play_label = if snap.paused {
        txt.status_paused
    } else if snap.stopped {
        txt.status_stopped
    } else {
        txt.status_playing
    };
    let full_title = format!("{} — {}", snap.artist, snap.title);
    let bitrate_txt = if snap.bitrate_kbps > 0 {
        format!("{} KBPS", snap.bitrate_kbps)
    } else {
        "--- KBPS".to_string()
    };

    let (win_drag, win_min, win_close, win_eq, win_pl) = (
        desktop.clone(),
        desktop.clone(),
        desktop.clone(),
        desktop.clone(),
        desktop,
    );

    let send_act = {
        let br = bridge.as_ref().map(|b| b.action_tx.clone());
        move |act: AudioAction| {
            if let Some(ref tx) = br {
                let _ = tx.send(act);
            }
        }
    };

    let sa_play_or_pause = send_act.clone();
    let sa_stop = send_act.clone();
    let sa_seek = send_act.clone();
    let sa_vol = send_act.clone();
    let sa_bal = send_act.clone();
    let sa_eq_toggle = send_act.clone();
    let sa_prev = send_act.clone();
    let sa_next = send_act.clone();
    let sa_open = send_act.clone();

    let pl_state = playlist.read();
    let shuffle_active = if pl_state.shuffle { "true" } else { "false" };
    let repeat_active = if pl_state.repeat { "true" } else { "false" };
    drop(pl_state);

    rsx! {
        div { class: "retro-audio-shell",
            header { class: "retro-titlebar",
                div {
                    class: "retro-brand",
                    onmousedown: move |_| { win_drag.drag(); },
                    img { class: "retro-brand-icon", src: "{logo_data_uri}", alt: "Logo" }
                    span { class: "retro-brand-text", "OTTERSWISS AUDIO" }
                }
                div { class: "row",
                    button {
                        class: "retro-btn",
                        title: strings(is_en).switch_language,
                        onclick: move |_| {
                            let next = lang.read().toggle();
                            lang.set(next);
                            next.save_persisted();
                        },
                        "{lang.read().code()}"
                    }
                    button {
                        class: "win-btn",
                        title: strings(is_en).minimize,
                        onclick: move |_| { win_min.set_minimized(true); },
                        "\u{E921}"
                    }
                    button {
                        class: "win-btn win-close-btn",
                        title: strings(is_en).close,
                        onclick: move |_| { win_close.close(); },
                        "\u{E8BB}"
                    }
                }
            }

            // Display Ámbar Cálido Retro
            div { class: "amber-display",
                div { class: "amber-marquee-box",
                    span { class: "amber-marquee-text", "{full_title}  ***  OTTERSWISS HIGH FIDELITY AUDIO  ***" }
                }

                div { class: "amber-metrics-grid",
                    div {
                        div { class: "amber-clock", "{pos_str}" }
                        span { class: "amber-status-lbl", "{play_label}" }
                    }

                    // Analizador de Espectro Ámbar Cálido (16 Bandas SVG)
                    svg {
                        class: "amber-spectrum-svg",
                        view_box: "0 0 160 38",
                        preserve_aspect_ratio: "none",
                        for (i, (&lvl, &pk)) in snap.spectrum_levels.iter().zip(snap.spectrum_peaks.iter()).enumerate() {
                            {
                                let x = i * 10 + 1;
                                let h = (lvl * 34.0).clamp(1.0, 34.0);
                                let y = 36.0 - h;
                                let pk_y = (36.0 - (pk * 34.0).clamp(1.0, 36.0)).clamp(0.0, 34.0);
                                rsx! {
                                    rect {
                                        key: "{i}",
                                        class: "spectrum-bar",
                                        x: "{x}",
                                        y: "{y:.1}",
                                        width: "8",
                                        height: "{h:.1}",
                                    }
                                    rect {
                                        class: "spectrum-peak",
                                        x: "{x}",
                                        y: "{pk_y:.1}",
                                        width: "8",
                                        height: "2",
                                    }
                                }
                            }
                        }
                    }

                    div { class: "amber-spec-tags",
                        span { class: "amber-spec-badge", "{bitrate_txt}" }
                        span { class: "amber-spec-badge", "{snap.sample_rate_khz:.1} KHZ" }
                        span { class: "amber-spec-badge", if snap.channels > 1 { "STEREO" } else { "MONO" } }
                        span { class: "amber-spec-badge", "{snap.format_name}" }
                    }
                }
            }

            // Deck de Controles Clásicos
            div { class: "retro-deck",
                div { class: "retro-seek-row",
                    input {
                        class: "retro-slider",
                        r#type: "range",
                        min: "0",
                        max: "{max_dur}",
                        step: "0.5",
                        value: "{cur_pos}",
                        oninput: move |ev| {
                            if let Ok(sec) = ev.value().parse::<f64>() {
                                sa_seek(AudioAction::Seek(sec));
                            }
                        },
                    }
                }

                div { class: "retro-btn-bar",
                    div { class: "retro-transport",
                        button {
                            class: "retro-btn",
                            title: "{txt.prev_track}",
                            onclick: move |_| {
                                let mut mut_pl = playlist;
                                let prev_opt = mut_pl.read().prev_index();
                                if let Some(prev) = prev_opt {
                                    mut_pl.write().current_idx = Some(prev);
                                    let p = mut_pl.read().tracks.get(prev).map(|t| t.path.clone());
                                    if let Some(path) = p {
                                        sa_prev(AudioAction::PlayTrack(path));
                                    }
                                    save_playlist_cache(&mut_pl.peek());
                                }
                            },
                            "|◀"
                        }
                        button {
                            class: "retro-btn",
                            title: "{txt.play_pause}",
                            onclick: move |_| {
                                if snap.stopped {
                                    let mut mut_pl = playlist;
                                    let idx = mut_pl.read().current_idx.or_else(|| {
                                        if mut_pl.read().tracks.is_empty() { None } else { Some(0) }
                                    });
                                    if let Some(i) = idx {
                                        let p = mut_pl.read().tracks.get(i).map(|t| t.path.clone());
                                        if let Some(path) = p {
                                            mut_pl.write().current_idx = Some(i);
                                            sa_play_or_pause(AudioAction::PlayTrack(path));
                                            return;
                                        }
                                    }
                                    if let Some(file) = rfd::FileDialog::new()
                                        .add_filter("Audio", &["mp3", "flac", "wav", "aac", "ogg", "wma", "m4a", "opus"])
                                        .pick_file()
                                    {
                                        mut_pl.write().add_and_select(&file);
                                        sa_play_or_pause(AudioAction::PlayTrack(file));
                                        save_playlist_cache(&mut_pl.peek());
                                    }
                                } else {
                                    sa_play_or_pause(AudioAction::TogglePause);
                                }
                            },
                            if snap.paused || snap.stopped { "▶" } else { "❚❚" }
                        }
                        button {
                            class: "retro-btn",
                            title: "{txt.stop}",
                            onclick: move |_| sa_stop(AudioAction::Stop),
                            "■"
                        }
                        button {
                            class: "retro-btn",
                            title: "{txt.next_track}",
                            onclick: move |_| {
                                let mut mut_pl = playlist;
                                let next_opt = mut_pl.read().next_index();
                                if let Some(next) = next_opt {
                                    mut_pl.write().current_idx = Some(next);
                                    let p = mut_pl.read().tracks.get(next).map(|t| t.path.clone());
                                    if let Some(path) = p {
                                        sa_next(AudioAction::PlayTrack(path));
                                    }
                                    save_playlist_cache(&mut_pl.peek());
                                }
                            },
                            "▶|"
                        }
                        button {
                            class: "retro-btn",
                            title: "{txt.open_file}",
                            onclick: move |_| {
                                if let Some(file) = rfd::FileDialog::new()
                                    .add_filter("Audio", &["mp3", "flac", "wav", "aac", "ogg", "wma", "m4a", "opus"])
                                    .pick_file()
                                {
                                    let mut mut_pl = playlist;
                                    mut_pl.write().add_and_select(&file);
                                    sa_open(AudioAction::PlayTrack(file));
                                    save_playlist_cache(&mut_pl.peek());
                                }
                            },
                            "⏏"
                        }
                    }

                    div { class: "retro-dials",
                        div { class: "retro-dial-group",
                            span { "VOL" }
                            input {
                                class: "dial-range",
                                r#type: "range",
                                min: "0",
                                max: "130",
                                step: "1",
                                value: "{vol_str}",
                                oninput: move |ev| {
                                    if let Ok(v) = ev.value().parse::<f64>() {
                                        sa_vol(AudioAction::SetVolume(v));
                                    }
                                },
                            }
                        }
                        div { class: "retro-dial-group",
                            span { "BAL" }
                            input {
                                class: "dial-range",
                                r#type: "range",
                                min: "-100",
                                max: "100",
                                step: "5",
                                value: "{bal_str}",
                                oninput: move |ev| {
                                    if let Ok(b) = ev.value().parse::<f64>() {
                                        sa_bal(AudioAction::SetBalance(b));
                                    }
                                },
                            }
                        }
                    }

                    div { class: "row",
                        button {
                            class: "retro-btn",
                            title: "{txt.shuffle}",
                            "data-active": "{shuffle_active}",
                            onclick: move |_| {
                                let mut mut_pl = playlist;
                                let next = !mut_pl.peek().shuffle;
                                mut_pl.write().shuffle = next;
                                save_playlist_cache(&mut_pl.peek());
                            },
                            "SHF"
                        }
                        button {
                            class: "retro-btn",
                            title: "{txt.repeat}",
                            "data-active": "{repeat_active}",
                            onclick: move |_| {
                                let mut mut_pl = playlist;
                                let next = !mut_pl.peek().repeat;
                                mut_pl.write().repeat = next;
                                save_playlist_cache(&mut_pl.peek());
                            },
                            "RPT"
                        }
                        button {
                            class: "retro-btn",
                            "data-active": if *show_eq.read() { "true" } else { "false" },
                            onclick: move |_| {
                                let next = !*show_eq.peek();
                                show_eq.set(next);
                                sync_window_height(&win_eq, next, *show_playlist.peek());
                            },
                            "EQ"
                        }
                        button {
                            class: "retro-btn",
                            "data-active": if *show_playlist.read() { "true" } else { "false" },
                            onclick: move |_| {
                                let next = !*show_playlist.peek();
                                show_playlist.set(next);
                                sync_window_height(&win_pl, *show_eq.peek(), next);
                            },
                            "PL"
                        }
                    }
                }
            }

            // Drawer de Ecualizador Acoplable
            if *show_eq.read() {
                div { class: "retro-drawer",
                    div { class: "row-between",
                        span { class: "amber-status-lbl", "{txt.eq_10_band}" }
                        button {
                            class: "retro-btn",
                            onclick: move |_| sa_eq_toggle(AudioAction::ToggleEq(!snap.eq_enabled)),
                            if snap.eq_enabled { "ON" } else { "OFF" }
                        }
                    }
                    div { class: "eq-rack",
                        for (idx, &lbl) in EQ_BANDS.iter().enumerate() {
                            {
                                let val_str = format!("{:.1}", snap.eq_gains[idx]);
                                let sa_eq_band = send_act.clone();
                                let mut snap_g = snap.clone();
                                rsx! {
                                    div { key: "{idx}", class: "eq-band",
                                        div { class: "eq-slider-wrap",
                                            input {
                                                class: "eq-slider",
                                                r#type: "range",
                                                min: "-12",
                                                max: "12",
                                                step: "0.5",
                                                value: "{val_str}",
                                                oninput: move |ev| {
                                                    if let Ok(v) = ev.value().parse::<f32>() {
                                                        snap_g.eq_gains[idx] = v;
                                                        sa_eq_band(AudioAction::SetEqBands(snap_g.eq_gains));
                                                    }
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

            // Drawer de Lista de Reproducción Acoplable
            if *show_playlist.read() {
                div { class: "retro-drawer",
                    div { class: "row-between",
                        span { class: "amber-status-lbl", "{(txt.playlist_header)(&playlist.read().tracks.len())}" }
                        div { class: "row",
                            button {
                                class: "retro-btn",
                                onclick: move |_| {
                                    if let Some(folder) = rfd::FileDialog::new().pick_folder() {
                                        let mut mut_pl = playlist;
                                        mut_pl.write().add_and_select(&folder);
                                        save_playlist_cache(&mut_pl.peek());
                                    }
                                },
                                "{txt.add_folder}"
                            }
                            button {
                                class: "retro-btn",
                                onclick: move |_| {
                                    let mut mut_pl = playlist;
                                    mut_pl.write().clear();
                                    save_playlist_cache(&mut_pl.peek());
                                },
                                "{txt.clear_list}"
                            }
                        }
                    }
                    div { class: "retro-playlist-items",
                        for (idx, track) in playlist.read().tracks.iter().enumerate() {
                            {
                                let is_active = playlist.read().current_idx == Some(idx);
                                let sa_play_track = send_act.clone();
                                let tr_path = track.path.clone();
                                rsx! {
                                    div {
                                        key: "{idx}",
                                        class: "playlist-row",
                                        "data-active": if is_active { "true" } else { "false" },
                                        onclick: move |_| {
                                            let mut mut_pl = playlist;
                                            mut_pl.write().current_idx = Some(idx);
                                            sa_play_track(AudioAction::PlayTrack(tr_path.clone()));
                                            save_playlist_cache(&mut_pl.peek());
                                        },
                                        span { "{idx + 1}. {track.artist} - {track.title}" }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

fn format_mmss(secs: f64) -> String {
    let total = secs.max(0.0).round() as u64;
    let mins = total / 60;
    let rem = total % 60;
    format!("{mins:02}:{rem:02}")
}
