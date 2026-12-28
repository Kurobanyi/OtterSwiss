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

Desde v8.1.0, selecciona RIFE Live y activa el botón FSR Vulkan (desactivado por defecto). El reproductor solo intenta FSR Vulkan si está presente el DLL nativo.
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
validado el hash, colocar el DLL en `target/debug/vs/`. A partir de v8.1.0 el flujo de release también construye y empaqueta el DLL nativo y sus licencias.

## Estado de verificación

- Parche aplicado a las tres fuentes originales, verificadas por SHA de Git.
- Pruebas del filtro antiguo bicúbico: 10/10, incluida preservación de tres
  planos de los originales. Pruebas Rust de RIFE: 9/9.
- CI compiló el DLL corregido en [431e104](https://github.com/Kurobanyi/OtterSwiss/commit/431e104b3e389993f8f51e2654bfcfba8b09f64e). La descarga se verificó contra el SHA-256 del artefacto y del DLL.
- Prueba adaptativa en RX 7600 con FSR Vulkan: 10/10, preservación byte por byte de los originales YUV420P10. ERR-34 cerrado.
- La compilación local no puede descargar dependencias por DNS; el binario probado procede de [CI](https://github.com/Kurobanyi/OtterSwiss/actions/runs/52383479729).

## Medición real - 28/12/2026

RX 7600, test.mp4 1920x1080 a 23,976 FPS; inicio a 420 s,
20 muestras de un segundo después de calentamiento. Audio silenciado.
El criterio exige 60 FPS, avance real, cero descartes y sincronización.

| Inferencia | Reescala | Avance | Descartes | Máx. A/V | Resultado |
|---|---|---:|---:|---:|---|
| 810p | Bicúbica | 100,0 % | 0 | 0,03 ms | OK |
| 810p | FSR Vulkan | 100,1 % | 0 | 0,04 ms | OK |
| 900p | Bicúbica | 92,5 % | 863 | 1406,38 ms | Insuficiente |
| 900p | FSR Vulkan | 90,0 % | 873 | 2018,25 ms | Insuficiente |

Las cuatro salidas declaran 1920x1080 a 60 FPS; el resultado de reloj y
descartes confirma que solo las dos de 810p sostienen la reproducción.
El puente D3D11 anterior había alcanzado 98,9 % y 951 descartes a 810p
(20 s), y 80,2 % a 900p (15 s). Las ventanas de distinta duración no
permiten comparar directamente todos los conteos.

### Calidad: PSNR de luminancia

24 cuadros del mismo segmento, 11 referencias impares reservadas.

| Inferencia | Bicúbica | FSR Vulkan |
|---|---:|---:|
| 810p | 30,227 dB | 30,141 dB |
| 900p | 30,329 dB | 30,240 dB |

FSR no mejora el PSNR en esta muestra; el efecto perceptual de nitidez
no se ha evaluado en metraje extenso. Se recomienda 810p con FSR Vulkan
en la RX 7600 y mantener el fallback bicúbico. No se garantiza la
reproducción prolongada a partir de una sola ventana de 20 s.
