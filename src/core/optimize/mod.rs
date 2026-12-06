//! Perfil de optimización: catálogo de ajustes, motor que los aplica y respaldo para revertirlos.

pub mod backup;
pub mod drift;
pub mod engine;
pub(crate) mod extra_tweaks;
pub mod metrics;
pub mod power_plan;
pub mod profiles;
pub(crate) mod registry_tweaks;
pub(crate) mod service_tweaks;
pub mod tweaks_catalog;
