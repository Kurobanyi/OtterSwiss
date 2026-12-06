# Reglas de src/core
- Sin unwrap()/expect() fuera de tests; usa el tipo de error de core/error.rs
- unsafe y llamadas a la API de Windows solo en core/platform/ (y mpv_ffi.rs para libmpv); cada bloque unsafe lleva un comentario SAFETY
- Operaciones de archivos con safe_fs; descargas y HTTP solo vía core/security/
- Todo cambio al sistema (registro, servicios, tweaks, debloat) debe poder revertirse: reutiliza backup/rollback existentes
- Cada módulo nuevo: carpeta con mod.rs, registrado en core/mod.rs, con tests usando test_util.rs
- No dupliques helpers: revisa core/platform/ antes de escribir uno nuevo