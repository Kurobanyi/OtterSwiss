# RIFE Vulkan + FSR 1.0 — rama experimental-dev

Dev 1, Dev 2 y Dev 3 son commits sucesivos de la misma rama; no se crean ramas
para cada prueba. Esta actualización conserva el comportamiento de Dev 2 y
los shaders oficiales de Dev 3.

## Arquitectura

El complemento nativo propio `otter-rife-vulkan.dll` usa un namespace
VapourSynth separado, `otterrife`, y se construye a partir de RIFE
`c3ec6aabc07c8fa37a4f58d7fed9e2ad1fc1b13f` y su submódulo NCNN fijado.
EASU lee el VkMat de salida de la red (sin el relleno de alineación);
RCAS opera en otro VkMat del mismo dispositivo y comando de cómputo.
Se descarga el RGB final una sola vez. No se vuelve a subir el cuadro
interpolado a una segunda API. Los originales de 1080p se seleccionan
fuera del filtro, como en Dev 2. En los cortes y repeticiones no se ejecuta
la red: se rellena el formato de salida por interpolación bilineal.

El reproductor solo intenta FSR Vulkan si está presente el DLL nativo.
Si falta o el filtro no sostiene el ritmo, se mantiene/reintenta bicúbico
a la misma altura de inferencia. El puente anterior D3D11 sigue disponible
para comparar mediante `-Fsr required`, pero ya no es el modo automático.

## Compilar y repetir en RX 7600

La compilación local exige Git, Python, CMake, Ninja y MSVC x64. Ejecutar en
el entorno de desarrollo de Visual Studio:

```powershell
./scripts/build-rife-vulkan-fsr.ps1 -TargetDir target/debug
./scripts/ensure-vapoursynth.ps1 -TargetDir target/debug
target/debug/vs/python.exe scripts/test-rife-adaptive.py vulkan
./scripts/test-rife-live.ps1 -VideoPath "$HOME/Downloads/test.mp4" -StartAt 420 -Seconds 20 -Height 810 -Fsr vulkan
# Repetir a 900p y con -Fsr off.
target/debug/vs/python.exe scripts/test-fsr-quality.py ruta/ffmpeg.exe "$HOME/Downloads/test.mp4" 420 vulkan
```

El workflow **Experimental RIFE Vulkan FSR** se ejecuta en la misma rama y
publica un artefacto `otter-rife-vulkan-x64` con el DLL y su SHA-256. Una vez
validado el hash, colocar el DLL en `target/debug/vs/`. El binario no forma
parte del instalador estable.

## Estado de verificación

- Parche aplicado a las tres fuentes originales, verificadas por SHA de Git.
- Pruebas del filtro antiguo bicúbico: 10/10, incluida preservación de tres
  planos de los originales. Pruebas Rust de RIFE: 9/9.
- CI compiló correctamente el primer DLL; en la RX 7600 el plugin sin FSR genera cuadros, pero activar FSR produce 0xc0000005 (ERR-34). Se corrige el contrato de reflexión NCNN y se deja abierto hasta revalidar en GPU.
- La compilación local nativa no pudo descargar el árbol de dependencias
  por un fallo de resolución DNS de GitHub. Pendientes la compilación nativa
  y los benchmarks FSR Vulkan con el video real; no se atribuyen resultados
  de Dev 3 al nuevo motor.
