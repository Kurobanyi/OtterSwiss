//! Subsistema del reproductor satélite (SmoothMotion 60-120 Hz, Upscaler GPU, shaders Anime4K/FSR, EQ y FLAC).

pub mod extractor;
pub mod host;
pub mod ipc;
pub mod mpv_ffi;
pub mod rife;
pub mod rife_live;
pub mod session;
pub mod shaders;
pub mod shell;
