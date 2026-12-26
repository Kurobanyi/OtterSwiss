//! Shaders GLSL de OtterSwiss: estilo FSR (con fórmula inspirada en AMD FidelityFX CAS, MIT) y estilo Anime4K.
//! Si existen shaders en `<carpeta_exe>\shaders\`, los prioriza automáticamente.

use std::fs;
use std::path::{Path, PathBuf};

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
    Fsr,
    Anime4kFast,
    Anime4kHq,
}

impl ShaderPreset {
    pub const ALL: [Self; 4] = [Self::None, Self::Fsr, Self::Anime4kFast, Self::Anime4kHq];

    pub fn key(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Fsr => "fsr",
            Self::Anime4kFast => "a4k_fast",
            Self::Anime4kHq => "a4k_hq",
        }
    }

    pub fn from_key(key: &str) -> Self {
        match key {
            "fsr" => Self::Fsr,
            "a4k_fast" => Self::Anime4kFast,
            "a4k_hq" => Self::Anime4kHq,
            _ => Self::None,
        }
    }

    pub fn next(self) -> Self {
        match self {
            Self::None => Self::Fsr,
            Self::Fsr => Self::Anime4kFast,
            Self::Anime4kFast => Self::Anime4kHq,
            Self::Anime4kHq => Self::None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::None => "Shaders: Off",
            Self::Fsr => "Estilo FSR (EASU+CAS)",
            Self::Anime4kFast => "Estilo Anime4K Fast",
            Self::Anime4kHq => "Estilo Anime4K HQ",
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
    }
}

fn ensure_builtin_shaders() -> Result<PathBuf, String> {
    let base = dirs::data_local_dir()
        .unwrap_or_else(std::env::temp_dir)
        .join("OtterSwiss")
        .join("shaders");
    fs::create_dir_all(&base).map_err(|e| e.to_string())?;

    let files = [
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

#[cfg(test)]
mod tests {
    use super::*;

    /// Regresión (`UI-31`): los presets antiguos de OtterMotion FG caen en `None` y el ciclo solo recorre shaders reales.
    #[test]
    fn presets_shaders_sin_ottermotion() {
        assert_eq!(ShaderPreset::ALL.len(), 4);
        assert_eq!(ShaderPreset::from_key("ottermotion_fg"), ShaderPreset::None);
        assert_eq!(ShaderPreset::from_key("om_fsr"), ShaderPreset::None);
        assert_eq!(ShaderPreset::from_key("om_a4k"), ShaderPreset::None);
        assert_eq!(ShaderPreset::None.next(), ShaderPreset::Fsr);
        assert_eq!(ShaderPreset::Fsr.next(), ShaderPreset::Anime4kFast);
        assert_eq!(ShaderPreset::Anime4kFast.next(), ShaderPreset::Anime4kHq);
        assert_eq!(ShaderPreset::Anime4kHq.next(), ShaderPreset::None);
    }
}
