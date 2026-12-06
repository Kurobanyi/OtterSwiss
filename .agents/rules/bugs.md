---
trigger: always_on
---

# Registro obligatorio de errores corregidos

Cada vez que se corrija un error o defecto en el proyecto:

1. Asignar el siguiente ID correlativo según su categoría (`B-`, `SYS-`, `UI-`, `ERR-`, `SEC-`, `CON-`, `ARQ-`, `UX-`, `TST-`).
2. Documentarlo en `docs/BUGS-detalle.md` con:
   - qué pasó y dónde (`archivo` / `función`),
   - cómo se corrigió y qué medida o test de regresión evita que vuelva a ocurrir,
   - evidencia de verificación (`cargo test`, `clippy`, etc.).
3. Actualizar los totales en la tabla de `docs/BUGS.md`.
