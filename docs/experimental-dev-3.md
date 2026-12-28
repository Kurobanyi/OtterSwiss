# Experimental Dev 3 — RIFE + FSR 1.0

## Diseño

RIFE 4.17 Lite genera los cuadros intermedios en Vulkan. Los originales
1080p se reservan en el reloj de salida de 60 Hz (misma regla de Dev 2).
EASU y RCAS oficiales de AMD se ejecutan en dos pases de cómputo D3D11
sobre RGB48, con RCAS a 1 stop y denoise, solo en los intermedios que
requieren escala. Los originales no pasan por esas etapas. El puente
reutiliza texturas, pero requiere transferencia CPU↔GPU porque RIFE
VapourSynth devuelve cuadros en memoria del sistema; no es zero-copy.
El reproductor intenta FSR en SDR y, si falla o hay sobrecarga, reintenta
bicúbico a la misma altura de RIFE antes de los perfiles inferiores.

## Prueba real (28/12/2026)

RX 7600, `test.mp4` de 1920×1080, 23,976 FPS, inicio a 420 s.
Audio silenciado, sincronización con reloj de audio; 4 s de calentamiento.
Se mide avance de reloj, descartes de mpv, desfase y cadencia nominal
de salida, no solo FPS declarados.

| Inferencia | Reescala | Ventana de muestras | Avance | Descartes | Máx. A/V | Resultado |
|---|---|---:|---:|---:|---:|---|
| 810p | Bicúbica | 15 s | 99,9 % | 0 | 0,04 ms | OK |
| 810p | FSR 1.0 | 20 s | 98,9 % | 951 | 274,33 ms | Insuficiente |
| 900p | Bicúbica | 15 s | 92,7 % | 663 | 1140,73 ms | Insuficiente |
| 900p | FSR 1.0 | 15 s | 80,2 % | 573 | 2805,42 ms | Insuficiente |

Las cuatro salidas declararon 1920×1080 a 60 FPS, pero solo la primera
cumplió el criterio estricto de reproducción. En el primer prototipo
RGBS de 32 bits, FSR alcanzó 81,0 % a 810p y 64,9 % a 900p; la ruta RGB48
mejora el avance sin resolver el problema. No comparar conteos absolutos
de descartes de ventanas de distinta duración como si fueran iguales.

## Calidad (experimento controlado)

Se decodificaron 24 cuadros del mismo punto del MP4, se ocultaron los
impares y se interpolaron con RIFE 2× a partir de 11,988 FPS. Se compararon
11 cuadros generados contra los reales reservados (PSNR de luma,
promediando MSE; se excluye el último por falta del vecino derecho).
No existe referencia real para los momentos nuevos de salida 60 Hz.

| Inferencia | Bicúbica | FSR EASU + RCAS |
|---|---:|---:|
| 810p | 30,227 dB | 30,132 dB |
| 900p | 30,329 dB | 30,231 dB |

En esta muestra, FSR no mejora PSNR; la nitidez puede cambiar la percepción
sin aumentar la fidelidad de píxeles. No se ha validado calidad subjetiva
en metraje extenso.

## Repetir

```powershell
powershell -ExecutionPolicy Bypass -File scripts/ensure-vapoursynth.ps1
target/debug/vs/python.exe scripts/test-rife-adaptive.py
./scripts/test-rife-live.ps1 -VideoPath "$HOME/Downloads/test.mp4" -StartAt 420 -Seconds 20 -Height 810 -Fsr required
# Repetir con -Height 900 y -Fsr off.
target/debug/vs/python.exe scripts/test-fsr-quality.py ruta/al/ffmpeg.exe "$HOME/Downloads/test.mp4" 420
```

Siguiente paso: integrar la reescala en el propio complemento Vulkan,
reutilizando las texturas RIFE y evitando la segunda transferencia.
