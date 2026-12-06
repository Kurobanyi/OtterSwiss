//! Parser local 100 % offline de mallas 3D (`.obj`, `.stl` ASCII/binario, `.glb` y `.gltf`) para el visor WebGL2.

use std::fs;
use std::path::Path;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;

use crate::core::error::{CoreError, CoreResult};

const MAX_MESH_BYTES: u64 = 128 * 1024 * 1024;
const MAX_TRIANGLES: usize = 250_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Axis3D {
    X,
    Y,
    Z,
}

#[derive(Debug, Clone)]
pub struct Mesh3D {
    pub name: String,
    pub format: &'static str,
    pub positions: Vec<f32>,
    pub normals: Vec<f32>,
    pub vertex_count: usize,
    pub triangle_count: usize,
}

/// Carga y normaliza una malla 3D (`.obj`, `.stl`, `.glb`, `.gltf`) centrada en el origen.
pub fn load_mesh(path: &Path) -> CoreResult<Mesh3D> {
    let meta = fs::metadata(path)?;
    if meta.len() > MAX_MESH_BYTES {
        return Err(CoreError::Validation(
            "El archivo 3D supera el límite de 128 MB".into(),
        ));
    }

    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase)
        .unwrap_or_default();
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "modelo".into());

    let bytes = fs::read(path)?;

    let (format, raw_positions) = match ext.as_str() {
        "obj" => ("OBJ", parse_obj(&bytes)?),
        "stl" => ("STL", parse_stl(&bytes)?),
        "glb" => ("GLB", parse_glb(&bytes)?),
        "gltf" => ("GLTF", parse_gltf(&bytes, path.parent())?),
        _ => {
            return Err(CoreError::Validation(format!(
                "Formato 3D no soportado: .{ext} (usa .obj, .stl, .glb o .gltf)"
            )));
        }
    };

    build_normalized_mesh(name, format, raw_positions)
}

fn build_normalized_mesh(
    name: String,
    format: &'static str,
    mut positions: Vec<f32>,
) -> CoreResult<Mesh3D> {
    let tri_count = positions.len() / 9;
    if tri_count == 0 {
        return Err(CoreError::Validation(
            "El archivo 3D no contiene triángulos válidos".into(),
        ));
    }
    let usable_floats = tri_count.min(MAX_TRIANGLES) * 9;
    positions.truncate(usable_floats);

    let mut min_v = [f32::INFINITY; 3];
    let mut max_v = [f32::NEG_INFINITY; 3];
    for chunk in positions.as_chunks::<3>().0 {
        for axis in 0..3 {
            if chunk[axis].is_finite() {
                min_v[axis] = min_v[axis].min(chunk[axis]);
                max_v[axis] = max_v[axis].max(chunk[axis]);
            }
        }
    }
    let center = [
        (min_v[0] + max_v[0]) * 0.5,
        (min_v[1] + max_v[1]) * 0.5,
        (min_v[2] + max_v[2]) * 0.5,
    ];
    let extent = (max_v[0] - min_v[0])
        .max(max_v[1] - min_v[1])
        .max(max_v[2] - min_v[2])
        .max(1e-6);
    let scale = 1.8 / extent;

    for chunk in positions.as_chunks_mut::<3>().0 {
        for axis in 0..3 {
            chunk[axis] = (chunk[axis] - center[axis]) * scale;
        }
    }

    let normals = recompute_normals(&positions);
    let vertex_count = positions.len() / 3;
    let triangle_count = vertex_count / 3;
    Ok(Mesh3D {
        name,
        format,
        positions,
        normals,
        vertex_count,
        triangle_count,
    })
}

fn recompute_normals(positions: &[f32]) -> Vec<f32> {
    let mut normals = Vec::with_capacity(positions.len());
    for tri in positions.as_chunks::<9>().0 {
        let ux = tri[3] - tri[0];
        let uy = tri[4] - tri[1];
        let uz = tri[5] - tri[2];
        let vx = tri[6] - tri[0];
        let vy = tri[7] - tri[1];
        let vz = tri[8] - tri[2];
        let mut nx = uy * vz - uz * vy;
        let mut ny = uz * vx - ux * vz;
        let mut nz = ux * vy - uy * vx;
        let len = (nx * nx + ny * ny + nz * nz).sqrt();
        if len > 1e-8 {
            nx /= len;
            ny /= len;
            nz /= len;
        } else {
            nx = 0.0;
            ny = 1.0;
            nz = 0.0;
        }
        for _ in 0..3 {
            normals.extend_from_slice(&[nx, ny, nz]);
        }
    }
    normals
}

/// Rota la malla 90° alrededor del eje indicado y recalcula normales.
pub fn rotate_mesh_90(mesh: &mut Mesh3D, axis: Axis3D) {
    for v in mesh.positions.as_chunks_mut::<3>().0 {
        let [x, y, z] = *v;
        *v = match axis {
            Axis3D::X => [x, -z, y],
            Axis3D::Y => [z, y, -x],
            Axis3D::Z => [-y, x, z],
        };
    }
    mesh.normals = recompute_normals(&mesh.positions);
}

/// Escala la malla de forma uniforme dentro de un rango seguro.
pub fn scale_mesh(mesh: &mut Mesh3D, factor: f32) {
    let f = factor.clamp(0.1, 10.0);
    for val in &mut mesh.positions {
        *val *= f;
    }
}

/// Refleja la malla sobre un eje invirtiendo el orden de vértices para conservar caras visibles.
pub fn flip_mesh(mesh: &mut Mesh3D, axis: Axis3D) {
    let idx = match axis {
        Axis3D::X => 0,
        Axis3D::Y => 1,
        Axis3D::Z => 2,
    };
    for v in mesh.positions.as_chunks_mut::<3>().0 {
        v[idx] = -v[idx];
    }
    for tri in mesh.positions.as_chunks_mut::<9>().0 {
        let b = [tri[3], tri[4], tri[5]];
        tri[3] = tri[6];
        tri[4] = tri[7];
        tri[5] = tri[8];
        tri[6] = b[0];
        tri[7] = b[1];
        tri[8] = b[2];
    }
    mesh.normals = recompute_normals(&mesh.positions);
}

/// Invierte la orientación de todos los triángulos y normales (útil para STL con caras al revés).
pub fn invert_normals(mesh: &mut Mesh3D) {
    for tri in mesh.positions.as_chunks_mut::<9>().0 {
        let b = [tri[3], tri[4], tri[5]];
        tri[3] = tri[6];
        tri[4] = tri[7];
        tri[5] = tri[8];
        tri[6] = b[0];
        tri[7] = b[1];
        tri[8] = b[2];
    }
    mesh.normals = recompute_normals(&mesh.positions);
}

/// Centra la malla en X/Z y apoya su base en `Y = 0`.
pub fn center_and_ground(mesh: &mut Mesh3D) {
    let mut min_v = [f32::INFINITY; 3];
    let mut max_v = [f32::NEG_INFINITY; 3];
    for v in mesh.positions.as_chunks::<3>().0 {
        for a in 0..3 {
            min_v[a] = min_v[a].min(v[a]);
            max_v[a] = max_v[a].max(v[a]);
        }
    }
    if !min_v[0].is_finite() {
        return;
    }
    let cx = (min_v[0] + max_v[0]) * 0.5;
    let cz = (min_v[2] + max_v[2]) * 0.5;
    let min_y = min_v[1];
    for v in mesh.positions.as_chunks_mut::<3>().0 {
        v[0] -= cx;
        v[1] -= min_y;
        v[2] -= cz;
    }
}

/// Exporta la malla editada a `.obj` o `.stl` binario según la extensión destino.
pub fn export_mesh(mesh: &Mesh3D, path: &Path) -> CoreResult<()> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase)
        .unwrap_or_else(|| "obj".to_string());
    match ext.as_str() {
        "stl" => {
            let tri_count = mesh.triangle_count as u32;
            let mut buf = Vec::with_capacity(84 + mesh.triangle_count * 50);
            let mut header = [0u8; 80];
            let tag = b"OtterSwiss 3D Viewer STL Export";
            header[..tag.len()].copy_from_slice(tag);
            buf.extend_from_slice(&header);
            buf.extend_from_slice(&tri_count.to_le_bytes());
            for (tri, nrm) in mesh
                .positions
                .as_chunks::<9>()
                .0
                .iter()
                .zip(mesh.normals.as_chunks::<9>().0.iter())
            {
                for f in &nrm[0..3] {
                    buf.extend_from_slice(&f.to_le_bytes());
                }
                for f in tri {
                    buf.extend_from_slice(&f.to_le_bytes());
                }
                buf.extend_from_slice(&0u16.to_le_bytes());
            }
            fs::write(path, buf)?;
            Ok(())
        }
        _ => {
            let mut out = String::with_capacity(mesh.vertex_count * 28);
            out.push_str("# Exported by OtterSwiss 3D Viewer\n");
            for v in mesh.positions.as_chunks::<3>().0 {
                out.push_str(&format!("v {:.6} {:.6} {:.6}\n", v[0], v[1], v[2]));
            }
            for t in 0..mesh.triangle_count {
                let a = t * 3 + 1;
                out.push_str(&format!("f {a} {} {}\n", a + 1, a + 2));
            }
            fs::write(path, out)?;
            Ok(())
        }
    }
}

fn parse_obj(bytes: &[u8]) -> CoreResult<Vec<f32>> {
    let text = String::from_utf8_lossy(bytes);
    let mut verts: Vec<[f32; 3]> = Vec::new();
    let mut out: Vec<f32> = Vec::new();

    for line in text.lines() {
        let line = line.trim();
        if let Some(rest) = line.strip_prefix("v ") {
            let mut nums = rest
                .split_whitespace()
                .filter_map(|s| s.parse::<f32>().ok());
            if let (Some(x), Some(y), Some(z)) = (nums.next(), nums.next(), nums.next()) {
                verts.push([x, y, z]);
            }
        } else if let Some(rest) = line.strip_prefix("f ") {
            let mut face_idx = Vec::new();
            for tok in rest.split_whitespace() {
                let raw = tok.split('/').next().unwrap_or("");
                if let Ok(idx) = raw.parse::<isize>() {
                    let resolved = if idx > 0 {
                        (idx - 1) as usize
                    } else if idx < 0 {
                        verts.len().saturating_sub(idx.unsigned_abs())
                    } else {
                        continue;
                    };
                    if resolved < verts.len() {
                        face_idx.push(resolved);
                    }
                }
            }
            if face_idx.len() >= 3 {
                let v0 = verts[face_idx[0]];
                for i in 1..(face_idx.len() - 1) {
                    let v1 = verts[face_idx[i]];
                    let v2 = verts[face_idx[i + 1]];
                    out.extend_from_slice(&v0);
                    out.extend_from_slice(&v1);
                    out.extend_from_slice(&v2);
                }
            }
        }
    }
    Ok(out)
}

fn parse_stl(bytes: &[u8]) -> CoreResult<Vec<f32>> {
    if bytes.len() >= 84 {
        let tri_count = u32::from_le_bytes([bytes[80], bytes[81], bytes[82], bytes[83]]) as usize;
        let expected = 84usize.saturating_add(tri_count.saturating_mul(50));
        if expected == bytes.len() && tri_count > 0 {
            let capped = tri_count.min(MAX_TRIANGLES);
            let mut out = Vec::with_capacity(capped * 9);
            for i in 0..capped {
                let base = 84 + i * 50 + 12;
                for v in 0..9 {
                    let off = base + v * 4;
                    let val = f32::from_le_bytes([
                        bytes[off],
                        bytes[off + 1],
                        bytes[off + 2],
                        bytes[off + 3],
                    ]);
                    out.push(val);
                }
            }
            return Ok(out);
        }
    }

    let text = String::from_utf8_lossy(bytes);
    let mut out = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if let Some(rest) = line.strip_prefix("vertex ") {
            let mut nums = rest
                .split_whitespace()
                .filter_map(|s| s.parse::<f32>().ok());
            if let (Some(x), Some(y), Some(z)) = (nums.next(), nums.next(), nums.next()) {
                out.extend_from_slice(&[x, y, z]);
            }
        }
    }
    Ok(out)
}

fn parse_glb(bytes: &[u8]) -> CoreResult<Vec<f32>> {
    if bytes.len() < 20 || &bytes[0..4] != b"glTF" {
        return Err(CoreError::Validation("Cabecera GLB inválida".into()));
    }
    let mut offset = 12usize;
    let mut json_slice: Option<&[u8]> = None;
    let mut bin_slice: Option<&[u8]> = None;

    while offset + 8 <= bytes.len() {
        let chunk_len = u32::from_le_bytes([
            bytes[offset],
            bytes[offset + 1],
            bytes[offset + 2],
            bytes[offset + 3],
        ]) as usize;
        let chunk_type = u32::from_le_bytes([
            bytes[offset + 4],
            bytes[offset + 5],
            bytes[offset + 6],
            bytes[offset + 7],
        ]);
        offset += 8;
        if offset + chunk_len > bytes.len() {
            break;
        }
        match chunk_type {
            0x4E4F_534A => json_slice = Some(&bytes[offset..offset + chunk_len]),
            0x004E_4942 => bin_slice = Some(&bytes[offset..offset + chunk_len]),
            _ => {}
        }
        offset += chunk_len;
    }

    let json_bytes =
        json_slice.ok_or_else(|| CoreError::Validation("GLB sin bloque JSON".into()))?;
    let doc: serde_json::Value = serde_json::from_slice(json_bytes)
        .map_err(|e| CoreError::Validation(format!("JSON GLB inválido: {e}")))?;
    let buffers = vec![bin_slice.unwrap_or(&[]).to_vec()];
    extract_gltf_triangles(&doc, &buffers)
}

fn parse_gltf(bytes: &[u8], base_dir: Option<&Path>) -> CoreResult<Vec<f32>> {
    let doc: serde_json::Value = serde_json::from_slice(bytes)
        .map_err(|e| CoreError::Validation(format!("JSON GLTF inválido: {e}")))?;
    let mut buffers = Vec::new();
    if let Some(buf_arr) = doc.get("buffers").and_then(|v| v.as_array()) {
        for b in buf_arr {
            let uri = b.get("uri").and_then(|v| v.as_str()).unwrap_or("");
            if let Some((_, b64)) = uri.split_once(";base64,") {
                let decoded = STANDARD
                    .decode(b64)
                    .map_err(|e| CoreError::Validation(format!("Buffer base64 inválido: {e}")))?;
                buffers.push(decoded);
            } else if !uri.is_empty() && !uri.contains("..") && !uri.contains(':') {
                if let Some(dir) = base_dir {
                    let bin_path = dir.join(uri);
                    let data = fs::read(&bin_path)?;
                    buffers.push(data);
                } else {
                    buffers.push(Vec::new());
                }
            } else {
                buffers.push(Vec::new());
            }
        }
    }
    extract_gltf_triangles(&doc, &buffers)
}

fn extract_gltf_triangles(doc: &serde_json::Value, buffers: &[Vec<u8>]) -> CoreResult<Vec<f32>> {
    let accessors = doc
        .get("accessors")
        .and_then(|v| v.as_array())
        .ok_or_else(|| CoreError::Validation("glTF sin accessors".into()))?;
    let views = doc
        .get("bufferViews")
        .and_then(|v| v.as_array())
        .ok_or_else(|| CoreError::Validation("glTF sin bufferViews".into()))?;
    let meshes = doc
        .get("meshes")
        .and_then(|v| v.as_array())
        .ok_or_else(|| CoreError::Validation("glTF sin mallas".into()))?;

    let mut out = Vec::new();
    for mesh in meshes {
        let Some(prims) = mesh.get("primitives").and_then(|v| v.as_array()) else {
            continue;
        };
        for prim in prims {
            let Some(pos_idx) = prim
                .get("attributes")
                .and_then(|a| a.get("POSITION"))
                .and_then(|v| v.as_u64())
                .map(|v| v as usize)
            else {
                continue;
            };
            let verts = read_vec3_accessor(accessors, views, buffers, pos_idx)?;
            if let Some(ind_idx) = prim
                .get("indices")
                .and_then(|v| v.as_u64())
                .map(|v| v as usize)
            {
                let indices = read_index_accessor(accessors, views, buffers, ind_idx)?;
                for tri in indices.as_chunks::<3>().0 {
                    if tri[0] < verts.len() && tri[1] < verts.len() && tri[2] < verts.len() {
                        out.extend_from_slice(&verts[tri[0]]);
                        out.extend_from_slice(&verts[tri[1]]);
                        out.extend_from_slice(&verts[tri[2]]);
                    }
                }
            } else {
                for tri in verts.as_chunks::<3>().0 {
                    out.extend_from_slice(&tri[0]);
                    out.extend_from_slice(&tri[1]);
                    out.extend_from_slice(&tri[2]);
                }
            }
        }
    }
    Ok(out)
}

fn read_vec3_accessor(
    accessors: &[serde_json::Value],
    views: &[serde_json::Value],
    buffers: &[Vec<u8>],
    idx: usize,
) -> CoreResult<Vec<[f32; 3]>> {
    let acc = accessors
        .get(idx)
        .ok_or_else(|| CoreError::Validation("Accessor POSITION fuera de rango".into()))?;
    let view_idx = acc
        .get("bufferView")
        .and_then(|v| v.as_u64())
        .ok_or_else(|| CoreError::Validation("Accessor sin bufferView".into()))?
        as usize;
    let count = acc.get("count").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
    let acc_off = acc.get("byteOffset").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
    let view = views
        .get(view_idx)
        .ok_or_else(|| CoreError::Validation("bufferView fuera de rango".into()))?;
    let buf_idx = view.get("buffer").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
    let view_off = view.get("byteOffset").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
    let stride = view
        .get("byteStride")
        .and_then(|v| v.as_u64())
        .map(|s| s as usize)
        .unwrap_or(12)
        .max(12);
    let buf = buffers
        .get(buf_idx)
        .ok_or_else(|| CoreError::Validation("Buffer glTF fuera de rango".into()))?;

    let mut res = Vec::with_capacity(count);
    for i in 0..count {
        let base = view_off + acc_off + i * stride;
        if base + 12 > buf.len() {
            break;
        }
        let x = f32::from_le_bytes([buf[base], buf[base + 1], buf[base + 2], buf[base + 3]]);
        let y = f32::from_le_bytes([buf[base + 4], buf[base + 5], buf[base + 6], buf[base + 7]]);
        let z = f32::from_le_bytes([buf[base + 8], buf[base + 9], buf[base + 10], buf[base + 11]]);
        res.push([x, y, z]);
    }
    Ok(res)
}

fn read_index_accessor(
    accessors: &[serde_json::Value],
    views: &[serde_json::Value],
    buffers: &[Vec<u8>],
    idx: usize,
) -> CoreResult<Vec<usize>> {
    let acc = accessors
        .get(idx)
        .ok_or_else(|| CoreError::Validation("Accessor indices fuera de rango".into()))?;
    let comp_type = acc
        .get("componentType")
        .and_then(|v| v.as_u64())
        .unwrap_or(5123);
    let count = acc.get("count").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
    let acc_off = acc.get("byteOffset").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
    let view_idx = acc
        .get("bufferView")
        .and_then(|v| v.as_u64())
        .ok_or_else(|| CoreError::Validation("Indices sin bufferView".into()))?
        as usize;
    let view = views
        .get(view_idx)
        .ok_or_else(|| CoreError::Validation("bufferView de índices fuera de rango".into()))?;
    let buf_idx = view.get("buffer").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
    let view_off = view.get("byteOffset").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
    let buf = buffers
        .get(buf_idx)
        .ok_or_else(|| CoreError::Validation("Buffer de índices fuera de rango".into()))?;

    let mut res = Vec::with_capacity(count);
    for i in 0..count {
        match comp_type {
            5121 => {
                let off = view_off + acc_off + i;
                if off < buf.len() {
                    res.push(usize::from(buf[off]));
                }
            }
            5123 => {
                let off = view_off + acc_off + i * 2;
                if off + 2 <= buf.len() {
                    res.push(usize::from(u16::from_le_bytes([buf[off], buf[off + 1]])));
                }
            }
            5125 => {
                let off = view_off + acc_off + i * 4;
                if off + 4 <= buf.len() {
                    res.push(u32::from_le_bytes([
                        buf[off],
                        buf[off + 1],
                        buf[off + 2],
                        buf[off + 3],
                    ]) as usize);
                }
            }
            _ => {}
        }
    }
    Ok(res)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parsea_obj_y_normaliza() {
        let obj = b"v 0 0 0\nv 2 0 0\nv 0 2 0\nf 1 2 3\n";
        let pos = parse_obj(obj).expect("obj válido");
        let mesh = build_normalized_mesh("tri.obj".into(), "OBJ", pos).expect("malla válida");
        assert_eq!(mesh.triangle_count, 1);
        assert_eq!(mesh.vertex_count, 3);
        assert_eq!(mesh.normals.len(), 9);
    }

    #[test]
    fn parsea_stl_ascii() {
        let stl = b"solid s\nfacet normal 0 0 1\nouter loop\nvertex 0 0 0\nvertex 1 0 0\nvertex 0 1 0\nendloop\nendfacet\nendsolid s\n";
        let pos = parse_stl(stl).expect("stl válido");
        assert_eq!(pos.len(), 9);
    }

    #[test]
    fn parsea_gltf_embebido_base64() {
        let mut raw = Vec::new();
        for f in [0.0f32, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0] {
            raw.extend_from_slice(&f.to_le_bytes());
        }
        let b64 = STANDARD.encode(&raw);
        let gltf = format!(
            r#"{{"buffers":[{{"uri":"data:application/octet-stream;base64,{b64}","byteLength":36}}],"bufferViews":[{{"buffer":0,"byteOffset":0,"byteLength":36}}],"accessors":[{{"bufferView":0,"componentType":5126,"count":3,"type":"VEC3"}}],"meshes":[{{"primitives":[{{"attributes":{{"POSITION":0}}}}]}}]}}"#
        );
        let pos = parse_gltf(gltf.as_bytes(), None).expect("gltf válido");
        assert_eq!(pos.len(), 9);
    }

    #[test]
    fn edicion_rotar_escalar_invertir_y_exportar_stl() {
        let pos = vec![0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0];
        let mut mesh = build_normalized_mesh("edit.obj".into(), "OBJ", pos).expect("malla");
        let n0 = mesh.normals[2];
        invert_normals(&mut mesh);
        assert!((mesh.normals[2] + n0).abs() < 1e-5);
        rotate_mesh_90(&mut mesh, Axis3D::Y);
        scale_mesh(&mut mesh, 1.5);
        center_and_ground(&mut mesh);
        let min_y = mesh
            .positions
            .as_chunks::<3>()
            .0
            .iter()
            .map(|v| v[1])
            .fold(f32::INFINITY, f32::min);
        assert!(min_y.abs() < 1e-5);
    }
}
