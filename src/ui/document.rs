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

/// Atajo global Ctrl+K / Cmd+K para abrir o cerrar el buscador rápido desde cualquier foco.
const COMMAND_PALETTE_SCRIPT: &str = r#"<script>
document.addEventListener('keydown', function (e) {
  var root = document.querySelector('.app-root-frameless');
  if (!root) return;
  if ((e.ctrlKey || e.metaKey) && !e.altKey && (e.key === 'k' || e.key === 'K')) {
    e.preventDefault();
    if (e.target === document.body || e.target === document.documentElement || !root.contains(e.target)) {
      root.dispatchEvent(new KeyboardEvent('keydown', { key: 'k', ctrlKey: true, bubbles: true }));
    }
  }
});
</script>"#;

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
.player-titlebar { border-bottom: 1px solid var(--stroke); }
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
.player-stage { flex: 1; min-height: 0; background: #000000; }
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
.player-seek-row { display: flex; align-items: center; gap: 10px; }
.player-time {
    min-width: 46px;
    font-family: var(--font-mono);
    font-size: var(--font-size-xs);
    color: var(--text-muted);
}
.player-time-end { text-align: right; }
.player-seek {
    flex: 1;
    height: 6px;
    cursor: pointer;
    accent-color: var(--accent);
}
.player-seek:focus-visible,
.player-vol-range:focus-visible,
.player-select:focus-visible,
.retro-btn:focus-visible,
.eq-slider:focus-visible,
.extract-slider:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 2px;
}
.player-controls-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    flex-wrap: wrap;
    gap: 8px;
}
.player-group { display: flex; align-items: center; gap: 6px; min-width: 0; }
.player-btn {
    min-height: 30px;
    padding: 4px 10px;
    border-radius: var(--radius-lg);
    font-size: var(--font-size-xs);
}
.player-play-btn { width: 36px; padding: 0; border-radius: var(--radius-pill); }
.player-vol-range { width: 78px; cursor: pointer; accent-color: var(--accent); }
.player-select {
    height: 30px;
    padding: 0 8px;
    border-radius: var(--radius-lg);
    border: 1px solid var(--stroke);
    background: var(--control-fill);
    color: var(--text);
    font-size: var(--font-size-xs);
    cursor: pointer;
    transition: border-color var(--motion-fast) var(--ease);
}
.player-select:hover { border-color: var(--stroke-strong); }
.player-select option { background: var(--surface); color: var(--text); }
.player-toast {
    padding: 2px 10px;
    border-radius: var(--radius-pill);
    background: var(--surface-subtle);
    border: 1px solid var(--stroke);
    font-size: var(--font-size-xs);
    color: var(--accent-text);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    max-width: 280px;
}
.player-fs-controls .top-titlebar { display: none; }
.player-fullscreen .top-titlebar,
.player-fullscreen .player-dock { display: none; }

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
.eq-title-group { display: flex; align-items: baseline; gap: 8px; min-width: 0; }
.eq-title { font-size: var(--font-size-sm); font-weight: 600; color: var(--text); white-space: nowrap; }
.eq-range-hint { font-family: var(--font-mono); font-size: 10px; color: var(--text-muted); white-space: nowrap; }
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
.eq-db[data-active="true"] { color: var(--accent-text); font-weight: 600; }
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
.eq-freq { font-family: var(--font-mono); font-size: 10px; line-height: 1; color: var(--text-muted); }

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
.extract-row { display: grid; grid-template-columns: 44px 1fr 48px; align-items: center; gap: 10px; }
.extract-slider { width: 100%; margin: 0; cursor: pointer; accent-color: var(--accent); }
"#;

const AUDIO_RETRO_CSS: &str = r#"
.retro-audio-shell,
.retro-audio-shell * {
    box-sizing: border-box;
}
.retro-audio-shell {
    --retro-accent: #ffb000;
    --retro-accent-dim: #cc8800;
    --retro-peak: #ffe680;
    --retro-glow: rgba(255, 176, 0, 0.24);
    --retro-screen-bg: #140e00;
    --retro-screen-border: #2a1a00;
    --retro-shell-bg: #0f1012;
    --retro-surface: #14161a;
    --retro-border: #2d3036;
    display: flex;
    flex-direction: column;
    width: 100vw;
    height: 100vh;
    background: var(--retro-shell-bg);
    color: #e5e5e5;
    user-select: none;
    overflow: hidden;
    border: 1px solid var(--retro-border);
}
.retro-audio-shell[data-skin="matrix"] {
    --retro-accent: #22ff66;
    --retro-accent-dim: #14a344;
    --retro-peak: #b8ffd0;
    --retro-glow: rgba(34, 255, 102, 0.22);
    --retro-screen-bg: #041409;
    --retro-screen-border: #0e381c;
    --retro-shell-bg: #0b100d;
}
.retro-audio-shell[data-skin="cobalt"] {
    --retro-accent: #38bdf8;
    --retro-accent-dim: #0284c7;
    --retro-peak: #bae6fd;
    --retro-glow: rgba(56, 189, 248, 0.25);
    --retro-screen-bg: #051324;
    --retro-screen-border: #0c2c4d;
    --retro-shell-bg: #0b111b;
}
.retro-audio-shell[data-skin="vapor"] {
    --retro-accent: #f472b6;
    --retro-accent-dim: #c084fc;
    --retro-peak: #67e8f9;
    --retro-glow: rgba(244, 114, 182, 0.25);
    --retro-screen-bg: #160824;
    --retro-screen-border: #3b175c;
    --retro-shell-bg: #120b1a;
}
.retro-audio-shell[data-skin="silver"] {
    --retro-accent: #5eead4;
    --retro-accent-dim: #2dd4bf;
    --retro-peak: #f0fdfa;
    --retro-glow: rgba(94, 234, 212, 0.2);
    --retro-screen-bg: #0f181c;
    --retro-screen-border: #263942;
    --retro-shell-bg: #181c20;
    --retro-surface: #20262c;
}
.retro-titlebar {
    height: 34px;
    flex-shrink: 0;
    display: flex;
    align-items: center;
    justify-content: space-between;
    background: linear-gradient(180deg, #262930 0%, #1a1c21 100%);
    border-bottom: 1px solid #000;
    padding: 0 8px 0 10px;
}
.retro-brand {
    flex: 1;
    display: flex;
    align-items: center;
    gap: 8px;
    cursor: move;
    min-width: 0;
}
.retro-brand-icon { width: 18px; height: 18px; flex-shrink: 0; }
.retro-brand-text { font-size: 11px; font-weight: 700; color: var(--retro-accent); letter-spacing: 0.5px; }

/* Display Retro Reactivo */
.amber-display {
    flex-shrink: 0;
    margin: 8px 10px 6px;
    padding: 8px 10px;
    background: var(--retro-screen-bg);
    border: 2px solid var(--retro-screen-border);
    box-shadow: inset 0 0 10px var(--retro-glow);
    border-radius: 4px;
    display: flex;
    flex-direction: column;
    gap: 6px;
    overflow: hidden;
}
.amber-marquee-box {
    height: 20px;
    overflow: hidden;
    position: relative;
    border-bottom: 1px dashed color-mix(in srgb, var(--retro-accent) 35%, transparent);
    display: flex;
    align-items: center;
}
.amber-marquee-text {
    position: absolute;
    white-space: nowrap;
    font-family: var(--font-mono);
    font-size: 12px;
    font-weight: 700;
    color: var(--retro-accent);
    text-shadow: 0 0 6px var(--retro-glow);
    animation: marquee-scroll 16s linear infinite;
}
@keyframes marquee-scroll {
    0% { transform: translateX(100%); }
    100% { transform: translateX(-100%); }
}

.amber-metrics-grid {
    display: grid;
    grid-template-columns: 78px minmax(0, 1fr) 74px;
    align-items: center;
    gap: 8px;
    width: 100%;
}
.amber-clock {
    font-family: var(--font-mono);
    font-size: 21px;
    font-weight: 800;
    color: var(--retro-accent);
    line-height: 1;
    text-shadow: 0 0 8px var(--retro-glow);
    letter-spacing: 1px;
}
.amber-status-lbl {
    font-size: 9px;
    font-weight: 700;
    color: var(--retro-accent-dim);
    letter-spacing: 0.4px;
    white-space: nowrap;
}

.amber-spec-tags {
    display: flex;
    flex-direction: column;
    align-items: flex-end;
    gap: 2px;
    min-width: 0;
}
.amber-spec-badge {
    font-family: var(--font-mono);
    font-size: 9px;
    font-weight: 700;
    color: var(--retro-accent);
    background: color-mix(in srgb, var(--retro-accent) 14%, transparent);
    padding: 1px 4px;
    border-radius: 2px;
    white-space: nowrap;
}

.amber-viz-box {
    cursor: pointer;
    border-radius: 3px;
    padding: 1px 2px;
}
.amber-viz-box:hover {
    background: color-mix(in srgb, var(--retro-accent) 8%, transparent);
}
.amber-spectrum-svg {
    width: 100%;
    height: 40px;
    display: block;
}
.spectrum-bar { fill: var(--retro-accent); opacity: 0.9; }
.spectrum-peak { fill: var(--retro-peak); }
.scope-axis { stroke: color-mix(in srgb, var(--retro-accent) 22%, transparent); stroke-width: 1; stroke-dasharray: 2 2; }
.scope-glow { fill: none; stroke: var(--retro-glow); stroke-width: 4; stroke-linecap: round; stroke-linejoin: round; }
.scope-line { fill: none; stroke: var(--retro-accent); stroke-width: 1.8; stroke-linecap: round; stroke-linejoin: round; }
.vu-track { fill: color-mix(in srgb, var(--retro-accent) 12%, transparent); }
.vu-fill { fill: var(--retro-accent); }
.vu-peak { fill: var(--retro-peak); }
.vu-lbl { fill: var(--retro-accent-dim); font-family: var(--font-mono); font-size: 8px; font-weight: 700; }

/* Deck de Controles Clásicos */
.retro-deck {
    flex-shrink: 0;
    padding: 4px 10px 8px;
    display: flex;
    flex-direction: column;
    gap: 8px;
}
.retro-seek-row {
    display: flex;
    align-items: center;
    gap: 8px;
}
.retro-slider {
    width: 100%;
    height: 5px;
    margin: 0;
    accent-color: var(--retro-accent);
    cursor: pointer;
}
.retro-btn-bar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 6px;
    width: 100%;
}
.retro-transport {
    display: flex;
    align-items: center;
    gap: 4px;
    flex-shrink: 0;
}
.retro-btn {
    height: 26px;
    min-width: 28px;
    padding: 0 7px;
    font-size: 11px;
    font-weight: 700;
    background: linear-gradient(180deg, #323640 0%, #1f2228 100%);
    border: 1px solid #454a55;
    color: #ddd;
    border-radius: 3px;
    cursor: pointer;
    flex-shrink: 0;
}
.retro-btn:active { background: #15171b; border-color: var(--retro-accent); color: var(--retro-accent); }
.retro-btn[data-active="true"] { background: color-mix(in srgb, var(--retro-accent) 16%, #14161a); border-color: var(--retro-accent); color: var(--retro-accent); }

.retro-dials {
    display: flex;
    align-items: center;
    gap: 8px;
    min-width: 0;
}
.retro-dial-group {
    display: flex;
    align-items: center;
    gap: 4px;
    font-size: 9px;
    font-weight: 700;
    color: #aaa;
}
.dial-range { width: 46px; margin: 0; accent-color: var(--retro-accent); cursor: pointer; }

/* Drawers acoplables de EQ y Playlist */
.retro-drawer {
    flex: 1;
    min-height: 110px;
    margin: 0 10px 8px;
    background: var(--retro-surface);
    border: 1px solid var(--retro-border);
    border-radius: 4px;
    padding: 8px;
    display: flex;
    flex-direction: column;
    gap: 6px;
    overflow: hidden;
}
.retro-playlist-items {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 2px;
}
.playlist-row {
    padding: 3px 6px;
    font-size: 11px;
    display: flex;
    justify-content: space-between;
    border-radius: 2px;
    cursor: pointer;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
}
.playlist-row:hover { background: #22262e; }
.playlist-row[data-active="true"] { background: color-mix(in srgb, var(--retro-accent) 16%, #14161a); color: var(--retro-accent); font-weight: 700; }
"#;

const VIEWER3D_SCRIPT: &str = r#"<script>
window.osViewer3D = (function() {
  let gl = null, prog = null, posBuf = null, normBuf = null, gridBuf = null, count = 0, gridCount = 0;
  let yaw = 0.6, pitch = 0.35, dist = 3.2, renderMode = 0, autoRotate = true, showGrid = true;
  let baseCol = [0.24, 0.56, 0.92];
  let dragging = false, lx = 0, ly = 0, raf = 0, boundCanvas = null;

  const VS = `#version 300 es
  in vec3 aPos; in vec3 aNorm;
  uniform mat4 uMvp; uniform mat3 uNormMat;
  out vec3 vNorm;
  void main() { vNorm = normalize(uNormMat * aNorm); gl_Position = uMvp * vec4(aPos, 1.0); }`;
  const FS = `#version 300 es
  precision highp float;
  in vec3 vNorm; out vec4 frag;
  uniform vec3 uColor; uniform int uMode;
  void main() {
    if (uMode == 4) { frag = vec4(uColor, 0.38); return; }
    vec3 n = normalize(vNorm);
    if (uMode == 2) { frag = vec4(n * 0.5 + 0.5, 1.0); return; }
    vec3 l1 = normalize(vec3(0.6, 0.85, 0.9));
    vec3 l2 = normalize(vec3(-0.7, -0.3, 0.5));
    float d1 = max(dot(n, l1), 0.0);
    float d2 = max(dot(n, l2), 0.0) * 0.35;
    float rim = pow(1.0 - abs(n.z), 2.2) * 0.32;
    vec3 col = uColor * (0.22 + d1 * 0.72 + d2) + vec3(0.96, 0.82, 0.42) * rim;
    float alpha = (uMode == 3) ? 0.42 : 1.0;
    frag = vec4(col, alpha);
  }`;

  function compile(g, type, src) {
    const s = g.createShader(type); g.shaderSource(s, src); g.compileShader(s); return s;
  }
  function mul4(a, b) {
    const r = new Float32Array(16);
    for (let i = 0; i < 4; i++) for (let j = 0; j < 4; j++)
      r[j*4+i] = a[i]*b[j*4] + a[4+i]*b[j*4+1] + a[8+i]*b[j*4+2] + a[12+i]*b[j*4+3];
    return r;
  }
  function persp(fov, aspect, n, f) {
    const t = 1 / Math.tan(fov / 2), nf = 1 / (n - f);
    return new Float32Array([t/aspect,0,0,0, 0,t,0,0, 0,0,(f+n)*nf,-1, 0,0,2*f*n*nf,0]);
  }
  function buildGrid(g) {
    const pts = [];
    const y = -0.95;
    for (let i = -5; i <= 5; i++) {
      const p = i * 0.35;
      pts.push(p, y, -1.75, p, y, 1.75, -1.75, y, p, 1.75, y, p);
    }
    gridBuf = g.createBuffer();
    g.bindBuffer(g.ARRAY_BUFFER, gridBuf);
    g.bufferData(g.ARRAY_BUFFER, new Float32Array(pts), g.STATIC_DRAW);
    gridCount = pts.length / 3;
  }
  function ensure() {
    const c = document.getElementById('os-viewer3d-canvas');
    if (!c) return false;
    if (boundCanvas !== c) {
      boundCanvas = c;
      gl = c.getContext('webgl2', { antialias: true, alpha: true });
      if (!gl) return false;
      prog = gl.createProgram();
      gl.attachShader(prog, compile(gl, gl.VERTEX_SHADER, VS));
      gl.attachShader(prog, compile(gl, gl.FRAGMENT_SHADER, FS));
      gl.linkProgram(prog);
      posBuf = gl.createBuffer(); normBuf = gl.createBuffer();
      buildGrid(gl);
      c.onmousedown = e => { dragging = true; lx = e.clientX; ly = e.clientY; };
      window.addEventListener('mouseup', () => dragging = false);
      window.addEventListener('mousemove', e => {
        if (!dragging) return;
        yaw += (e.clientX - lx) * 0.01; pitch = Math.max(-1.48, Math.min(1.48, pitch + (e.clientY - ly) * 0.01));
        lx = e.clientX; ly = e.clientY;
      });
      c.onwheel = e => { e.preventDefault(); dist = Math.max(1.0, Math.min(12.0, dist + e.deltaY * 0.002)); };
    }
    return !!gl;
  }
  function draw() {
    raf = requestAnimationFrame(draw);
    if (!gl || !boundCanvas) return;
    if (autoRotate && !dragging) yaw += 0.007;
    const w = boundCanvas.clientWidth || 640, h = boundCanvas.clientHeight || 360;
    if (boundCanvas.width !== w || boundCanvas.height !== h) { boundCanvas.width = w; boundCanvas.height = h; }
    gl.viewport(0, 0, w, h);
    gl.clearColor(0, 0, 0, 0); gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
    gl.enable(gl.DEPTH_TEST); gl.enable(gl.BLEND); gl.blendFunc(gl.SRC_ALPHA, gl.ONE_MINUS_SRC_ALPHA);
    gl.useProgram(prog);

    const cy = Math.cos(yaw), sy = Math.sin(yaw), cx = Math.cos(pitch), sx = Math.sin(pitch);
    const ry = new Float32Array([cy,0,-sy,0, 0,1,0,0, sy,0,cy,0, 0,0,0,1]);
    const rx = new Float32Array([1,0,0,0, 0,cx,sx,0, 0,-sx,cx,0, 0,0,0,1]);
    const tr = new Float32Array([1,0,0,0, 0,1,0,0, 0,0,1,0, 0,0,-dist,1]);
    const mv = mul4(tr, mul4(rx, ry));
    const mvp = mul4(persp(0.8, w / h, 0.1, 50.0), mv);
    const nm = new Float32Array([mv[0],mv[1],mv[2], mv[4],mv[5],mv[6], mv[8],mv[9],mv[10]]);
    gl.uniformMatrix4fv(gl.getUniformLocation(prog, 'uMvp'), false, mvp);
    gl.uniformMatrix3fv(gl.getUniformLocation(prog, 'uNormMat'), false, nm);

    const ap = gl.getAttribLocation(prog, 'aPos');
    const an = gl.getAttribLocation(prog, 'aNorm');

    if (showGrid && gridCount > 0) {
      gl.uniform3fv(gl.getUniformLocation(prog, 'uColor'), [0.55, 0.65, 0.82]);
      gl.uniform1i(gl.getUniformLocation(prog, 'uMode'), 4);
      gl.bindBuffer(gl.ARRAY_BUFFER, gridBuf); gl.enableVertexAttribArray(ap); gl.vertexAttribPointer(ap, 3, gl.FLOAT, false, 0, 0);
      gl.disableVertexAttribArray(an); gl.vertexAttrib3f(an, 0, 1, 0);
      gl.drawArrays(gl.LINES, 0, gridCount);
    }

    if (count > 0) {
      if (renderMode === 3) gl.depthMask(false);
      gl.uniform3fv(gl.getUniformLocation(prog, 'uColor'), baseCol);
      gl.uniform1i(gl.getUniformLocation(prog, 'uMode'), renderMode);
      gl.bindBuffer(gl.ARRAY_BUFFER, posBuf); gl.enableVertexAttribArray(ap); gl.vertexAttribPointer(ap, 3, gl.FLOAT, false, 0, 0);
      gl.bindBuffer(gl.ARRAY_BUFFER, normBuf); gl.enableVertexAttribArray(an); gl.vertexAttribPointer(an, 3, gl.FLOAT, false, 0, 0);
      gl.drawArrays(renderMode === 1 ? gl.LINES : gl.TRIANGLES, 0, count);
      if (renderMode === 3) gl.depthMask(true);
    }
  }
  return {
    load(pos, norm) {
      if (!ensure()) return;
      gl.bindBuffer(gl.ARRAY_BUFFER, posBuf); gl.bufferData(gl.ARRAY_BUFFER, new Float32Array(pos), gl.STATIC_DRAW);
      gl.bindBuffer(gl.ARRAY_BUFFER, normBuf); gl.bufferData(gl.ARRAY_BUFFER, new Float32Array(norm), gl.STATIC_DRAW);
      count = Math.floor(pos.length / 3);
      if (!raf) draw();
    },
    setRenderMode(m) { renderMode = m | 0; },
    setColor(r, g, b) { baseCol = [r, g, b]; },
    setGrid(v) { showGrid = !!v; },
    setAutoRotate(v) { autoRotate = !!v; },
    setView(y, p, d) { yaw = y; pitch = p; dist = d; autoRotate = false; },
    reset() { yaw = 0.6; pitch = 0.35; dist = 3.2; }
  };
})();
</script>"#;

pub fn document_head() -> String {
    format!(
        "<style>{}</style>{}{}{}",
        include_str!("../../assets/main.css"),
        FOCUS_TRAP_SCRIPT,
        COMMAND_PALETTE_SCRIPT,
        VIEWER3D_SCRIPT
    )
}

pub fn player_document_head() -> String {
    format!(
        "<style>{}\n{}</style>{}{}",
        include_str!("../../assets/main.css"),
        PLAYER_CSS,
        FOCUS_TRAP_SCRIPT,
        PLAYER_KEY_BRIDGE_SCRIPT
    )
}

pub fn audio_document_head() -> String {
    format!(
        "<style>{}\n{}\n{}</style>{}",
        include_str!("../../assets/main.css"),
        PLAYER_CSS,
        AUDIO_RETRO_CSS,
        FOCUS_TRAP_SCRIPT
    )
}

pub fn sync_document_attrs(css_theme: &'static str, html_lang: &'static str) {
    document::eval(&format!(
        "document.documentElement.dataset.theme = '{css_theme}'; document.documentElement.lang = '{html_lang}';"
    ));
}
