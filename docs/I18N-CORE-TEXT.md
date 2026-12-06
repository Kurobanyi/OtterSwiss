# Diseño: Migración de `core_text.rs` a traducciones por identificador (ID)

## Problema actual

Hoy `src/ui/i18n/core_text.rs` traduce los textos que llegan desde `src/core/` mediante coincidencia exacta de cadenas en español (`match es { "Texto en español…" => "English text…" }`) y plantillas de prefijo/sufijo (`TEMPLATES`).

Esto tiene tres fragilidades claras (evidenciadas ya durante la Fase 1 de v6.4.0):

1. **Acoplamiento frágil a la redacción:** cambiar una coma, un acento o una palabra en `tweaks_catalog.rs`, `debloat/catalog.rs` o `engine.rs` rompe el test `catalogos_de_core_traducidos` o deja el texto sin traducir en inglés.
2. **Duplicación de literales:** cada texto vive dos veces en el binario (en `core` y como clave en `core_text.rs`).
3. **Plantillas dinámicas limitadas:** los mensajes con parámetros (nombres de servicios, listas de impresoras, contadores) dependen de `split` sobre prefijos y sufijos en español.

## Propuesta de arquitectura

Separar completamente la identidad semántica en `core` de la presentación en `ui/i18n`:

### 1. Identificadores tipados en `core`

- Los elementos estáticos del catálogo (`RegistryTweakSpec`, `ServiceTweakSpec`, `TaskTweakSpec`, `CommandTweakSpec`, `TweakCategory`) ya poseen `id: &'static str` único (verificado por `all_tweaks_have_unique_ids_and_sources`).
- Los mensajes estructurados de progreso, aviso y error pasarán a usar un `enum CoreMessage` (o `CoreMessageKey`) con parámetros tipados:

```rust
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CoreMessage {
    TweakLabel(&'static str),
    TweakDescription(&'static str),
    Category(TweakCategory),
    SpoolerBlockedByPrinters(Vec<String>),
    BackupMissingForItem(String),
    RollbackStepPower,
    RollbackStepTask,
    // …
}
```

### 2. Resolución exhaustiva en `ui/i18n/`

- `src/ui/i18n/core_catalog.rs` expondrá `tweak_label(id, en)`, `tweak_desc(id, en)` y `format_core_message(&CoreMessage, en)`.
- Para `enum` (`TweakCategory`, `CoreMessage`), el compilador de Rust garantiza exhaustividad en tiempo de compilación: es imposible olvidar una traducción al añadir una variante.
- Para `id: &'static str`, un único test unitario comprobará que cada `id` de `REGISTRY_TWEAKS`, `SERVICE_TWEAKS`, `TASK_TWEAKS` y `COMMAND_TWEAKS` tiene entrada en `ES` y `EN`.

### 3. Plan de migración incremental (sin Big Bang)

1. **Paso A:** Migrar `TweakCategory` y `kind_badge` a `enum` + match exhaustivo en `ui/i18n/`.
2. **Paso B:** Migrar `label` y `description` de `tweaks_catalog.rs` a búsqueda por `id` en `ui/i18n/tweaks.rs` (eliminando `label`/`description` literales de `core_text.rs`).
3. **Paso C:** Migrar `debloat/catalog.rs` por `id` de paquete.
4. **Paso D:** Sustituir `TEMPLATES` por `enum CoreMessage` y eliminar `core_text.rs`.

## Criterios de aceptación

- Cero coincidencias por literal español en `ui/i18n/`.
- `tests/indicadores.rs` mantiene `if en` ≤ techo actual.
- `cargo clippy --all-targets -- -D warnings` y `cargo test` en verde en cada paso.
