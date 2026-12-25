//! Lógica de la app, sin Dioxus ni nada de presentación. Capas, de abajo hacia arriba:
//! `error` → `platform` → `security` → funciones (`optimize`, `debloat`, `uninstall`, `archive`, `store`,
//! `cleaner`, `dns`, `startup`, `analyzer`, `monitor`, `player`, `audio`…). Una capa no importa de las que están encima.

// HE-14: ninguna función de core pasa del techo de `clippy.toml` (hoy la mayor tiene 176 líneas; CL-05 las va partiendo).
#![warn(clippy::too_many_lines)]

pub mod error;
pub mod platform;
pub mod security;

pub mod analyzer;
pub mod archive;
pub mod audio;
pub mod cleaner;
pub mod cli;
pub mod context_menu;
pub mod debloat;
pub mod diagnostics;
pub mod dns;
pub mod drivers;
pub mod hardware;
pub mod hash;
pub mod monitor;
pub mod optimize;
pub mod player;
pub mod prefs_backup;
pub(crate) mod progress;
pub mod repair;
pub mod rollback;
pub mod startup;
pub mod store;
pub(crate) mod sys_tools;
pub mod system_report;
#[cfg(test)]
pub(crate) mod test_util;
pub mod uninstall;
pub mod updater;
pub mod viewer3d;
