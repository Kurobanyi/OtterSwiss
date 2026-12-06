---
trigger: always_on
---

# Verificación de `libmpv-2.dll` antes de probar multimedia

Cada vez que se vaya a probar `otterswiss-player.exe` o `otterswiss-audio.exe` en local (`target\debug\` o `target\release\`):

1. Comprobar si `libmpv-2.dll` existe junto al ejecutable.
2. Si falta, ejecutar `powershell -ExecutionPolicy Bypass -File scripts\ensure-libmpv.ps1 -TargetDir target\debug` (o `target\release`) antes de indicarle al usuario el comando de prueba.
