//! El documento HTML de cada ventana: estilos, script de foco de los diálogos y atributos de `<html>`.

use dioxus::prelude::*;

/// UI-09: con un `[role=dialog]` abierto, Tab y Mayús+Tab recorren solo sus controles.
const FOCUS_TRAP_SCRIPT: &str = r#"<script>
document.addEventListener('keydown', function (e) {
  if (e.key !== 'Tab') return;
  var dialogs = document.querySelectorAll('[role=dialog]');
  if (!dialogs.length) return;
  var dialog = dialogs[dialogs.length - 1];
  var items = Array.prototype.filter.call(
    dialog.querySelectorAll('button, input, select, textarea, a[href], [tabindex]:not([tabindex="-1"])'),
    function (el) { return !el.disabled && el.offsetParent !== null; });
  if (!items.length) { e.preventDefault(); dialog.focus(); return; }
  var first = items[0], last = items[items.length - 1];
  if (!dialog.contains(document.activeElement)) { e.preventDefault(); first.focus(); }
  else if (e.shiftKey && document.activeElement === first) { e.preventDefault(); last.focus(); }
  else if (!e.shiftKey && document.activeElement === last) { e.preventDefault(); first.focus(); }
});
</script>"#;

/// Mantiene el foco de teclado dentro de `.player-shell` aunque el dock esté oculto en pantalla completa.
const PLAYER_KEY_BRIDGE_SCRIPT: &str = r#"<script>
document.addEventListener('keydown', function (e) {
  var shell = document.querySelector('.player-shell');
  if (!shell) return;
  if (e.target === document.body || e.target === document.documentElement || !shell.contains(e.target)) {
    shell.focus();
    shell.dispatchEvent(new KeyboardEvent('keydown', { key: e.key, code: e.code, bubbles: true }));
  }
});
</script>"#;

const PLAYER_CSS: &str = r#"
.player-shell {
    display: flex;
    flex-direction: column;
    width: 100vw;
    height: 100vh;
    overflow: hidden;
    background: var(--bg);
    color: var(--text);
    outline: none;
}
.player-titlebar {
    border-bottom: 1px solid var(--stroke);
}
.player-file-pill {
    max-width: 340px;
    padding: 2px 10px;
    border-radius: var(--radius-pill);
    background: var(--surface-subtle);
    border: 1px solid var(--stroke);
    font-size: var(--font-size-xs);
    color: var(--text-muted);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
}
.player-stage {
    flex: 1;
    min-height: 0;
    background: #000000;
}
.player-dock {
    flex-shrink: 0;
    height: 94px;
    padding: 8px 16px 10px;
    background: var(--surface);
    border-top: 1px solid var(--stroke);
    display: flex;
    flex-direction: column;
    justify-content: space-between;
    gap: 6px;
    user-select: none;
}
.player-seek-row {
    display: flex;
    align-items: center;
    gap: 10px;
}
.player-time {
    min-width: 46px;
    font-family: var(--font-mono);
    font-size: var(--font-size-xs);
    color: var(--text-muted);
}
.player-time-end {
    text-align: right;
}
.player-seek {
    flex: 1;
    height: 6px;
    cursor: pointer;
    accent-color: var(--accent);
}
.player-controls-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
}
.player-group {
    display: flex;
    align-items: center;
    gap: 6px;
    min-width: 0;
}
.player-btn {
    min-height: 30px;
    padding: 4px 10px;
    border-radius: var(--radius-lg);
    font-size: var(--font-size-xs);
}
.player-play-btn {
    width: 36px;
    padding: 0;
    border-radius: var(--radius-pill);
}
.player-vol-range {
    width: 78px;
    cursor: pointer;
    accent-color: var(--accent);
}
.player-select {
    height: 30px;
    padding: 0 8px;
    border-radius: var(--radius-lg);
    border: 1px solid var(--stroke);
    background: var(--control-fill);
    color: var(--text);
    font-size: var(--font-size-xs);
    cursor: pointer;
}
.player-select option {
    background: var(--surface);
    color: var(--text);
}
.player-toast {
    font-size: var(--font-size-xs);
    color: var(--accent-text);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    max-width: 240px;
}
.player-fs-controls .top-titlebar {
    display: none;
}
.player-fullscreen .top-titlebar,
.player-fullscreen .player-dock {
    display: none;
}

/* Consola flotante del Ecualizador de 10 bandas */
.eq-shell {
    display: flex;
    flex-direction: column;
    width: 100vw;
    height: 100vh;
    padding: 12px 14px;
    gap: 10px;
    box-sizing: border-box;
    background: var(--bg);
    color: var(--text);
    overflow: hidden;
    user-select: none;
}
.eq-topbar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    flex-shrink: 0;
}
.eq-title-group {
    display: flex;
    align-items: baseline;
    gap: 8px;
    min-width: 0;
}
.eq-title {
    font-size: var(--font-size-sm);
    font-weight: 600;
    color: var(--text);
    white-space: nowrap;
}
.eq-range-hint {
    font-family: var(--font-mono);
    font-size: 10px;
    color: var(--text-muted);
    white-space: nowrap;
}
.eq-rack {
    flex: 1;
    min-height: 0;
    display: grid;
    grid-template-columns: repeat(10, minmax(0, 1fr));
    gap: 4px;
    padding: 10px 8px 8px;
    background: var(--surface);
    border: 1px solid var(--stroke);
    border-radius: var(--radius-lg);
}
.eq-band {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: space-between;
    height: 100%;
    min-height: 0;
    gap: 6px;
}
.eq-db {
    font-family: var(--font-mono);
    font-size: 10px;
    line-height: 1;
    color: var(--text-muted);
    font-variant-numeric: tabular-nums;
}
.eq-db[data-active="true"] {
    color: var(--accent-text);
    font-weight: 600;
}
.eq-slider-wrap {
    position: relative;
    flex: 1;
    min-height: 0;
    width: 100%;
    display: flex;
    align-items: center;
    justify-content: center;
}
.eq-slider-wrap::before {
    content: "";
    position: absolute;
    left: 6px;
    right: 6px;
    top: 50%;
    height: 1px;
    background: var(--stroke);
    pointer-events: none;
}
.eq-slider {
    position: relative;
    z-index: 1;
    writing-mode: vertical-lr;
    direction: rtl;
    height: 100%;
    width: 24px;
    margin: 0;
    padding: 0;
    background: transparent;
    border: none;
    box-shadow: none;
    accent-color: var(--accent);
    cursor: ns-resize;
}
.eq-freq {
    font-family: var(--font-mono);
    font-size: 10px;
    line-height: 1;
    color: var(--text-muted);
}

/* Ventana flotante del Extractor FLAC */
.extract-shell {
    display: flex;
    flex-direction: column;
    justify-content: space-between;
    width: 100vw;
    height: 100vh;
    padding: 14px 16px;
    gap: 10px;
    box-sizing: border-box;
    background: var(--bg);
    color: var(--text);
    overflow: hidden;
    user-select: none;
}
.extract-card {
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding: 12px 14px;
    background: var(--surface);
    border: 1px solid var(--stroke);
    border-radius: var(--radius-lg);
}
.extract-row {
    display: grid;
    grid-template-columns: 44px 1fr 48px;
    align-items: center;
    gap: 10px;
}
.extract-slider {
    width: 100%;
    margin: 0;
    cursor: pointer;
    accent-color: var(--accent);
}
"#;

/// TE-22: los estilos van una sola vez en el `<head>` de cada ventana, con el script de foco de los diálogos.
pub fn document_head() -> String {
    format!(
        "<style>{}</style>{}",
        include_str!("../../assets/main.css"),
        FOCUS_TRAP_SCRIPT
    )
}

/// Cabecera HTML dedicada para la ventana satélite del reproductor multimedia y sus paneles flotantes.
pub fn player_document_head() -> String {
    format!(
        "<style>{}\n{}</style>{}{}",
        include_str!("../../assets/main.css"),
        PLAYER_CSS,
        FOCUS_TRAP_SCRIPT,
        PLAYER_KEY_BRIDGE_SCRIPT
    )
}

/// TE-04 e IN-07: copia el tema y el idioma a `<html>` (color-scheme, scrollbars, lectores de pantalla); la raíz de
/// la app ya los lleva desde el primer render.
pub fn sync_document_attrs(css_theme: &'static str, html_lang: &'static str) {
    document::eval(&format!(
        "document.documentElement.dataset.theme = '{css_theme}'; document.documentElement.lang = '{html_lang}';"
    ));
}
