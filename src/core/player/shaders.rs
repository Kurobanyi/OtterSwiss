//! Shaders GLSL de OtterSwiss: Frame Generation propio (OtterMotion FG), estilo FSR (con fórmula inspirada en AMD FidelityFX CAS, MIT) y estilo Anime4K.
//! Si existen shaders en `<carpeta_exe>\shaders\`, los prioriza automáticamente.

use std::fs;
use std::path::{Path, PathBuf};

const OTTERMOTION_FLOW_GLSL: &str = r#"//!HOOK SCALED
//!BIND HOOKED
//!SAVE OTTER_MOTION_FIELD
//!WIDTH HOOKED.w 0.5 *
//!HEIGHT HOOKED.h 0.5 *
//!DESC OtterSwiss OtterMotion FG - Structure-Tensor Optical Flow

float otter_luma(vec3 rgb) {
    return dot(rgb, vec3(0.2126, 0.7152, 0.0722));
}

vec2 otter_grad(vec2 pos, vec2 px) {
    float tl = otter_luma(HOOKED_tex(pos + vec2(-px.x, -px.y)).rgb);
    float tc = otter_luma(HOOKED_tex(pos + vec2(  0.0, -px.y)).rgb);
    float tr = otter_luma(HOOKED_tex(pos + vec2( px.x, -px.y)).rgb);
    float ml = otter_luma(HOOKED_tex(pos + vec2(-px.x,   0.0)).rgb);
    float mr = otter_luma(HOOKED_tex(pos + vec2( px.x,   0.0)).rgb);
    float bl = otter_luma(HOOKED_tex(pos + vec2(-px.x,  px.y)).rgb);
    float bc = otter_luma(HOOKED_tex(pos + vec2(  0.0,  px.y)).rgb);
    float br = otter_luma(HOOKED_tex(pos + vec2( px.x,  px.y)).rgb);
    float dx = ((tr + 2.0 * mr + br) - (tl + 2.0 * ml + bl)) * 0.25;
    float dy = ((bl + 2.0 * bc + br) - (tl + 2.0 * tc + tr)) * 0.25;
    return vec2(dx, dy);
}

vec4 hook() {
    vec2 pos = HOOKED_pos;
    vec2 p1 = HOOKED_pt * 1.5;
    vec2 p2 = HOOKED_pt * 3.0;

    // Tensor de estructura en 2 escalas (fino + grueso) para ignorar ruido isotrópico y estabilizar bordes.
    vec2 g0 = otter_grad(pos, p1);
    vec2 g1 = otter_grad(pos + vec2(-p2.x, 0.0), p2);
    vec2 g2 = otter_grad(pos + vec2( p2.x, 0.0), p2);
    vec2 g3 = otter_grad(pos + vec2(0.0, -p2.y), p2);
    vec2 g4 = otter_grad(pos + vec2(0.0,  p2.y), p2);

    float jxx = g0.x * g0.x * 0.36 + (g1.x * g1.x + g2.x * g2.x + g3.x * g3.x + g4.x * g4.x) * 0.16;
    float jyy = g0.y * g0.y * 0.36 + (g1.y * g1.y + g2.y * g2.y + g3.y * g3.y + g4.y * g4.y) * 0.16;
    float jxy = g0.x * g0.y * 0.36 + (g1.x * g1.y + g2.x * g2.y + g3.x * g3.y + g4.x * g4.y) * 0.16;

    float trace = jxx + jyy;
    float diff = jxx - jyy;
    float root = sqrt(diff * diff + 4.0 * jxy * jxy);
    float l1 = 0.5 * (trace + root);
    float l2 = 0.5 * (trace - root);

    // Coherencia direccional: alta en bordes de movimiento reales, baja en ruido plano o texto cruzado.
    float coherence = (l1 + l2 > 0.0002) ? clamp((l1 - l2) / (l1 + l2 + 0.0002), 0.0, 1.0) : 0.0;
    vec2 dir = (jxx >= jyy) ? vec2(l1 - jyy, jxy) : vec2(jxy, l1 - jxx);
    float dlen = length(dir);
    dir = (dlen > 0.00001) ? dir / dlen : vec2(0.0);

    float mag = sqrt(max(l1, 0.0));
    float energy = clamp(mag * 4.4, 0.0, 1.0) * smoothstep(0.18, 0.72, coherence);

    return vec4(dir * 0.5 + 0.5, energy, coherence);
}
"#;

const OTTERMOTION_WARP_GLSL: &str = r#"//!HOOK MAIN
//!BIND HOOKED
//!BIND OTTER_MOTION_FIELD
//!DESC OtterSwiss OtterMotion FG - Occlusion-Aware Bilateral Warping

float otter_warp_luma(vec3 rgb) {
    return dot(rgb, vec3(0.2126, 0.7152, 0.0722));
}

vec4 hook() {
    vec2 pos = HOOKED_pos;
    vec2 px = HOOKED_pt;

    vec4 flow = OTTER_MOTION_FIELD_tex(pos);
    vec2 motion_vec = (flow.xy - 0.5) * 2.0;
    float energy = flow.z;
    float coherence = flow.w;

    vec4 center = HOOKED_tex(pos);
    if (energy < 0.02) {
        return center;
    }

    float c_luma = otter_warp_luma(center.rgb);
    float scale = (1.5 + 3.2 * coherence) * energy;
    vec2 off1 = motion_vec * px * scale;
    vec2 off2 = off1 * 0.5;

    vec4 f1 = HOOKED_tex(pos + off1);
    vec4 f2 = HOOKED_tex(pos + off2);
    vec4 b1 = HOOKED_tex(pos - off1);
    vec4 b2 = HOOKED_tex(pos - off2);

    // Pesos bilaterales por similitud de luminancia: protegen texto, HUD y cortes de escena.
    float wf1 = exp(-abs(otter_warp_luma(f1.rgb) - c_luma) * 14.0) * 0.55;
    float wf2 = exp(-abs(otter_warp_luma(f2.rgb) - c_luma) * 14.0) * 0.45;
    float wb1 = exp(-abs(otter_warp_luma(b1.rgb) - c_luma) * 14.0) * 0.55;
    float wb2 = exp(-abs(otter_warp_luma(b2.rgb) - c_luma) * 14.0) * 0.45;

    float w_sum = wf1 + wf2 + wb1 + wb2;
    vec4 accum = f1 * wf1 + f2 * wf2 + b1 * wb1 + b2 * wb2;
    vec4 warp_est = (w_sum > 0.001) ? (accum / w_sum) : center;

    // Si hay desacuerdo fuerte (oclusión / cambio de plano), vuelve al fotograma original.
    float agree = clamp(w_sum * 0.5, 0.0, 1.0);
    return mix(center, warp_est, energy * agree * 0.78);
}
"#;

const OTTERMOTION_CLAMP_GLSL: &str = r#"//!HOOK POSTKERNEL
//!BIND HOOKED
//!DESC OtterSwiss OtterMotion FG - Occlusion Clamping & 4K Crisp

vec4 hook() {
    vec2 pos = HOOKED_pos;
    vec2 px = HOOKED_pt;

    vec4 src = HOOKED_tex(pos);
    vec3 c = src.rgb;
    vec3 n = HOOKED_tex(pos + vec2(0.0, -px.y)).rgb;
    vec3 s = HOOKED_tex(pos + vec2(0.0,  px.y)).rgb;
    vec3 w = HOOKED_tex(pos + vec2(-px.x, 0.0)).rgb;
    vec3 e = HOOKED_tex(pos + vec2( px.x, 0.0)).rgb;

    vec3 mn = min(c, min(min(n, s), min(w, e)));
    vec3 mx = max(c, max(max(n, s), max(w, e)));

    // Realce adaptativo suave tipo CAS para compensar `tscale-blur=1.15` sin generar halos.
    vec3 amp = sqrt(clamp(min(mn, 1.0 - mx) / max(mx, vec3(0.0001)), 0.0, 1.0));
    vec3 weight = amp * (-1.0 / 6.8);
    vec3 crisp = (c + weight * (n + s + w + e)) / (1.0 + 4.0 * weight);

    return vec4(clamp(crisp, mn, mx), src.a);
}
"#;

const FSR_EASU_GLSL: &str = r#"//!HOOK LUMA
//!BIND HOOKED
//!DESC OtterSwiss FSR-Style Edge Upscaler (LUMA)
//!WHEN OUTPUT.w LUMA.w > OUTPUT.h LUMA.h > +
//!WIDTH OUTPUT.w
//!HEIGHT OUTPUT.h

vec4 hook() {
    vec2 px = HOOKED_pt;
    vec2 pos = HOOKED_pos;

    float c = HOOKED_tex(pos).x;
    float n = HOOKED_tex(pos + vec2(0.0, -px.y)).x;
    float s = HOOKED_tex(pos + vec2(0.0,  px.y)).x;
    float w = HOOKED_tex(pos + vec2(-px.x, 0.0)).x;
    float e = HOOKED_tex(pos + vec2( px.x, 0.0)).x;

    float nw = HOOKED_tex(pos + vec2(-px.x, -px.y)).x;
    float ne = HOOKED_tex(pos + vec2( px.x, -px.y)).x;
    float sw = HOOKED_tex(pos + vec2(-px.x,  px.y)).x;
    float se = HOOKED_tex(pos + vec2( px.x,  px.y)).x;

    float gx = abs(e - w) + 0.5 * (abs(ne - nw) + abs(se - sw));
    float gy = abs(s - n) + 0.5 * (abs(sw - nw) + abs(se - ne));
    float dir_x = clamp((gy - gx) / (gx + gy + 0.0001), -1.0, 1.0);

    float min4 = min(min(n, s), min(w, e));
    float max4 = max(max(n, s), max(w, e));

    float horz = 0.5 * (w + e) - 0.125 * (nw + ne + sw + se - 4.0 * c);
    float vert = 0.5 * (n + s) - 0.125 * (nw + ne + sw + se - 4.0 * c);
    float edge_blend = mix(vert, horz, dir_x * 0.5 + 0.5);
    float res = clamp(mix(c, edge_blend, 0.42), min(c, min4), max(c, max4));

    return vec4(res, 0.0, 0.0, 1.0);
}
"#;

const FSR_CAS_GLSL: &str = r#"//!HOOK POSTKERNEL
//!BIND HOOKED
//!DESC OtterSwiss AMD FidelityFX CAS Sharpening

vec4 hook() {
    vec2 px = HOOKED_pt;
    vec2 pos = HOOKED_pos;

    vec4 src = HOOKED_tex(pos);
    vec3 c = src.rgb;
    vec3 n = HOOKED_tex(pos + vec2(0.0, -px.y)).rgb;
    vec3 s = HOOKED_tex(pos + vec2(0.0,  px.y)).rgb;
    vec3 w = HOOKED_tex(pos + vec2(-px.x, 0.0)).rgb;
    vec3 e = HOOKED_tex(pos + vec2( px.x, 0.0)).rgb;

    vec3 mn = min(c, min(min(n, s), min(w, e)));
    vec3 mx = max(c, max(max(n, s), max(w, e)));

    vec3 amp = clamp(min(mn, 1.0 - mx) / max(mx, vec3(0.0001)), 0.0, 1.0);
    amp = sqrt(amp);

    float peak = -1.0 / mix(8.0, 5.2, 0.72);
    vec3 weight = amp * peak;
    vec3 out_rgb = (c + weight * (n + s + w + e)) / (1.0 + 4.0 * weight);

    return vec4(clamp(out_rgb, mn, mx), src.a);
}
"#;

const ANIME4K_GRAD_GLSL: &str = r#"//!HOOK LUMA
//!BIND HOOKED
//!SAVE A4K_GRAD
//!DESC OtterSwiss Anime4K-Style Edge Gradient

vec4 hook() {
    vec2 px = HOOKED_pt;
    vec2 pos = HOOKED_pos;

    float tl = HOOKED_tex(pos + vec2(-px.x, -px.y)).x;
    float tc = HOOKED_tex(pos + vec2(  0.0, -px.y)).x;
    float tr = HOOKED_tex(pos + vec2( px.x, -px.y)).x;
    float ml = HOOKED_tex(pos + vec2(-px.x,   0.0)).x;
    float mc = HOOKED_tex(pos).x;
    float mr = HOOKED_tex(pos + vec2( px.x,   0.0)).x;
    float bl = HOOKED_tex(pos + vec2(-px.x,  px.y)).x;
    float bc = HOOKED_tex(pos + vec2(  0.0,  px.y)).x;
    float br = HOOKED_tex(pos + vec2( px.x,  px.y)).x;

    float gx = (tr + 2.0 * mr + br) - (tl + 2.0 * ml + bl);
    float gy = (bl + 2.0 * bc + br) - (tl + 2.0 * tc + tr);
    float grad = clamp(sqrt(gx * gx + gy * gy), 0.0, 1.0);

    return vec4(mc, grad, 0.0, 1.0);
}
"#;

const ANIME4K_LINE_GLSL: &str = r#"//!HOOK LUMA
//!BIND HOOKED
//!BIND A4K_GRAD
//!DESC OtterSwiss Anime4K-Style Line Thin & Crisp

vec4 hook() {
    vec2 px = HOOKED_pt;
    vec2 pos = HOOKED_pos;

    float c = HOOKED_tex(pos).x;
    vec2 g_n = A4K_GRAD_tex(pos + vec2(0.0, -px.y)).xy;
    vec2 g_s = A4K_GRAD_tex(pos + vec2(0.0,  px.y)).xy;
    vec2 g_w = A4K_GRAD_tex(pos + vec2(-px.x, 0.0)).xy;
    vec2 g_e = A4K_GRAD_tex(pos + vec2( px.x, 0.0)).xy;
    float g_c = A4K_GRAD_tex(pos).y;

    float darkest = min(min(g_n.x, g_s.x), min(g_w.x, g_e.x));
    float lightest = max(max(g_n.x, g_s.x), max(g_w.x, g_e.x));
    float target = (g_n.y + g_s.y > g_w.y + g_e.y)
        ? mix(c, darkest, 0.45)
        : mix(c, lightest, 0.15);

    float strength = smoothstep(0.06, 0.40, g_c) * 0.55;
    float res = clamp(mix(c, target, strength), darkest, lightest);

    return vec4(res, 0.0, 0.0, 1.0);
}
"#;

const ANIME4K_DEBLUR_GLSL: &str = r#"//!HOOK POSTKERNEL
//!BIND HOOKED
//!DESC OtterSwiss Anime4K-Style Deblur & Clamp

vec4 hook() {
    vec2 px = HOOKED_pt;
    vec2 pos = HOOKED_pos;

    vec4 src = HOOKED_tex(pos);
    vec3 c = src.rgb;
    vec3 n = HOOKED_tex(pos + vec2(0.0, -px.y)).rgb;
    vec3 s = HOOKED_tex(pos + vec2(0.0,  px.y)).rgb;
    vec3 w = HOOKED_tex(pos + vec2(-px.x, 0.0)).rgb;
    vec3 e = HOOKED_tex(pos + vec2( px.x, 0.0)).rgb;

    vec3 mn = min(c, min(min(n, s), min(w, e)));
    vec3 mx = max(c, max(max(n, s), max(w, e)));
    vec3 avg = 0.25 * (n + s + w + e);
    vec3 sharp = clamp(c + (c - avg) * 0.65, mn, mx);

    return vec4(sharp, src.a);
}
"#;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShaderPreset {
    None,
    OtterMotionFg,
    Fsr,
    Anime4kFast,
    Anime4kHq,
    OtterMotionPlusFsr,
    OtterMotionPlusAnime4k,
}

impl ShaderPreset {
    pub const ALL: [Self; 7] = [
        Self::None,
        Self::OtterMotionFg,
        Self::Fsr,
        Self::Anime4kFast,
        Self::Anime4kHq,
        Self::OtterMotionPlusFsr,
        Self::OtterMotionPlusAnime4k,
    ];

    pub fn key(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::OtterMotionFg => "ottermotion_fg",
            Self::Fsr => "fsr",
            Self::Anime4kFast => "a4k_fast",
            Self::Anime4kHq => "a4k_hq",
            Self::OtterMotionPlusFsr => "om_fsr",
            Self::OtterMotionPlusAnime4k => "om_a4k",
        }
    }

    pub fn from_key(key: &str) -> Self {
        match key {
            "ottermotion_fg" => Self::OtterMotionFg,
            "fsr" => Self::Fsr,
            "a4k_fast" => Self::Anime4kFast,
            "a4k_hq" => Self::Anime4kHq,
            "om_fsr" => Self::OtterMotionPlusFsr,
            "om_a4k" => Self::OtterMotionPlusAnime4k,
            _ => Self::None,
        }
    }

    pub fn next(self) -> Self {
        match self {
            Self::None => Self::OtterMotionFg,
            Self::OtterMotionFg => Self::Fsr,
            Self::Fsr => Self::Anime4kFast,
            Self::Anime4kFast => Self::Anime4kHq,
            Self::Anime4kHq => Self::OtterMotionPlusFsr,
            Self::OtterMotionPlusFsr => Self::OtterMotionPlusAnime4k,
            Self::OtterMotionPlusAnime4k => Self::None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::None => "Shaders: Off",
            Self::OtterMotionFg => "OtterMotion FG",
            Self::Fsr => "Estilo FSR (EASU+CAS)",
            Self::Anime4kFast => "Estilo Anime4K Fast",
            Self::Anime4kHq => "Estilo Anime4K HQ",
            Self::OtterMotionPlusFsr => "OtterMotion + Estilo FSR",
            Self::OtterMotionPlusAnime4k => "OtterMotion + Estilo Anime4K",
        }
    }
}

/// Garantiza los shaders integrados en `%LOCALAPPDATA%\OtterSwiss\shaders` y devuelve las rutas a cargar.
pub fn resolve_shader_paths(preset: ShaderPreset) -> Result<Vec<PathBuf>, String> {
    if preset == ShaderPreset::None {
        return Ok(Vec::new());
    }

    let builtin_dir = ensure_builtin_shaders()?;
    let user_dir = user_shaders_dir();

    let om_flow = builtin_dir.join("otterswiss_ottermotion_flow.glsl");
    let om_warp = builtin_dir.join("otterswiss_ottermotion_warp.glsl");
    let om_clamp = builtin_dir.join("otterswiss_ottermotion_clamp.glsl");

    let fsr_easu = pick_user_or_builtin(
        &user_dir,
        "FSR.glsl",
        &builtin_dir,
        "otterswiss_fsr_easu.glsl",
    );
    let fsr_cas = pick_user_or_builtin(
        &user_dir,
        "CAS.glsl",
        &builtin_dir,
        "otterswiss_fsr_cas.glsl",
    );
    let a4k_grad = builtin_dir.join("otterswiss_anime4k_grad.glsl");
    let a4k_line = builtin_dir.join("otterswiss_anime4k_line.glsl");
    let a4k_deblur = builtin_dir.join("otterswiss_anime4k_deblur.glsl");

    match preset {
        ShaderPreset::None => Ok(Vec::new()),
        ShaderPreset::OtterMotionFg => Ok(vec![om_flow, om_warp, om_clamp]),
        ShaderPreset::Fsr => Ok(vec![fsr_easu, fsr_cas]),
        ShaderPreset::Anime4kFast => {
            if let Some(custom) = find_official_anime4k(&user_dir, false) {
                return Ok(custom);
            }
            Ok(vec![a4k_grad, a4k_line])
        }
        ShaderPreset::Anime4kHq => {
            if let Some(custom) = find_official_anime4k(&user_dir, true) {
                return Ok(custom);
            }
            Ok(vec![a4k_grad, a4k_line, a4k_deblur])
        }
        ShaderPreset::OtterMotionPlusFsr => Ok(vec![om_flow, om_warp, fsr_easu, fsr_cas, om_clamp]),
        ShaderPreset::OtterMotionPlusAnime4k => {
            let mut list = vec![om_flow, om_warp];
            if let Some(custom) = find_official_anime4k(&user_dir, false) {
                list.extend(custom);
            } else {
                list.push(a4k_grad);
                list.push(a4k_line);
            }
            list.push(om_clamp);
            Ok(list)
        }
    }
}

fn ensure_builtin_shaders() -> Result<PathBuf, String> {
    let base = dirs::data_local_dir()
        .unwrap_or_else(std::env::temp_dir)
        .join("OtterSwiss")
        .join("shaders");
    fs::create_dir_all(&base).map_err(|e| e.to_string())?;

    let files = [
        ("otterswiss_ottermotion_flow.glsl", OTTERMOTION_FLOW_GLSL),
        ("otterswiss_ottermotion_warp.glsl", OTTERMOTION_WARP_GLSL),
        ("otterswiss_ottermotion_clamp.glsl", OTTERMOTION_CLAMP_GLSL),
        ("otterswiss_fsr_easu.glsl", FSR_EASU_GLSL),
        ("otterswiss_fsr_cas.glsl", FSR_CAS_GLSL),
        ("otterswiss_anime4k_grad.glsl", ANIME4K_GRAD_GLSL),
        ("otterswiss_anime4k_line.glsl", ANIME4K_LINE_GLSL),
        ("otterswiss_anime4k_deblur.glsl", ANIME4K_DEBLUR_GLSL),
    ];
    for (name, body) in files {
        let target = base.join(name);
        let unchanged = fs::read_to_string(&target).is_ok_and(|cur| cur == body);
        if !unchanged {
            fs::write(&target, body).map_err(|e| e.to_string())?;
        }
    }
    Ok(base)
}

fn user_shaders_dir() -> Option<PathBuf> {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|dir| dir.join("shaders")))
        .filter(|dir| dir.is_dir())
}

fn pick_user_or_builtin(
    user_dir: &Option<PathBuf>,
    user_file: &str,
    builtin_dir: &Path,
    builtin_file: &str,
) -> PathBuf {
    if let Some(dir) = user_dir {
        let candidate = dir.join(user_file);
        if candidate.is_file() {
            return candidate;
        }
    }
    builtin_dir.join(builtin_file)
}

fn find_official_anime4k(user_dir: &Option<PathBuf>, high_quality: bool) -> Option<Vec<PathBuf>> {
    let dir = user_dir.as_ref()?;
    let ultra = dir.join("Anime4K-Ultra_DbL.glsl");
    if high_quality && ultra.is_file() {
        return Some(vec![ultra]);
    }
    let names: &[&str] = if high_quality {
        &[
            "Anime4K_Clamp_Highlights.glsl",
            "Anime4K_Restore_CNN_M.glsl",
            "Anime4K_Upscale_CNN_x2_M.glsl",
        ]
    } else {
        &[
            "Anime4K_Clamp_Highlights.glsl",
            "Anime4K_Restore_CNN_S.glsl",
            "Anime4K_Upscale_CNN_x2_S.glsl",
        ]
    };
    let found: Vec<PathBuf> = names
        .iter()
        .map(|n| dir.join(n))
        .filter(|p| p.is_file())
        .collect();
    if found.len() == names.len() {
        Some(found)
    } else {
        None
    }
}
