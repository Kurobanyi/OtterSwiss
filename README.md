# OtterSwiss 🦦🇨🇭

<div align="center">

**Suite portable nativa Win32 de optimización, diagnóstico, utilidades de sistema y gestión de software para Windows 10 y 11 (x64).**

[![Rust Edition 2024](https://img.shields.io/badge/Rust-2024_Edition-orange.svg?style=flat-square&logo=rust)](https://www.rust-lang.org)
[![MSRV](https://img.shields.io/badge/MSRV-1.93+-blue.svg?style=flat-square&logo=rust)](https://blog.rust-lang.org)
[![Dioxus 0.7](https://img.shields.io/badge/GUI-Dioxus_0.7-00c8b3.svg?style=flat-square)](https://dioxuslabs.com)
[![Platform](https://img.shields.io/badge/Platform-Windows_10_%2F_11_x64-0078D4.svg?style=flat-square&logo=windows)](https://www.microsoft.com/windows)
[![License: MIT](https://img.shields.io/badge/License-MIT-green.svg?style=flat-square)](LICENSE)

[**Español**](README.md) • [**English**](README.en.md)

</div>

---

## 🌟 ¿Qué es OtterSwiss?

**OtterSwiss** es una «navaja suiza» de ingeniería de sistemas escrita completamente en **Rust** (Edición 2024) y renderizada mediante **Dioxus 0.7** con WebView2 nativo de Windows. Diseñada bajo una filosofía **estrictamente anti-placebo**, garantiza que cada acción ejecutada en el sistema operativo sea real, segura, medible y 100% reversible.

La aplicación arranca por defecto en **Modo Estándar (asInvoker)** respetando la seguridad de Windows (`SEC-17`). Todas las consultas de lectura y herramientas de usuario operan sin pedir permisos de Administrador innecesarios; las acciones a nivel de máquina ofrecen elevación limpia bajo demanda (UAC) mediante un clic.

---

## 🚀 Módulos y Capacidades

### 1. 📊 Monitor de Procesos y Conexiones en Vivo (Fase 4)
- **Métricas precisas sin impacto:** Muestreo diferencial de CPU %, consumo de memoria RAM de trabajo (*Working Set*) y transferencias de disco I/O (`bytes/s`) usando las APIs del kernel de Windows (`GetProcessTimes`, `GetProcessIoCounters`, `GetSystemTimes`), sin causar actividad en reposo.
- **Protección BSoD:** Clasificación estricta de procesos críticos del kernel y subsistema de Windows (`ntoskrnl.exe`, `csrss.exe`, `lsass.exe`, etc.) con bloqueo automático de terminación para impedir caídas accidentales.
- **Conexiones activas:** Mapeo de sockets IPv4 e IPv6 TCP y UDP en tiempo real (`GetExtendedTcpTable` / `GetExtendedUdpTable`), identificando al instante el proceso y PID propietario, con filtros por estado (`LISTEN`, `ESTABLISHED`, etc.).

### 2. 💽 Salud de Discos S.M.A.R.T. y NVMe (Fase 2)
- **Diagnóstico físico:** Consulta nativa de registros NVMe Health Log (`0x02`) y comandos ATA S.M.A.R.T. (`IOCTL_STORAGE_PREDICT_FAILURE`).
- **Transparencia técnica:** Dictamen claro (`Bien`, `Atención`, `Crítico`, `No disponible`) explicando la regla evaluada (porcentaje de vida útil, sectores reasignados, errores pendientes, bloques incorregibles o advertencias de temperatura).

### 3. 📂 Analizador de Espacio y Duplicados (Fase 3)
- **Escaneo paralelo y seguro:** Recorrido multihilo (`std::thread::scope`) mediante `FindFirstFileExW` / `FindNextFileW` ignorando estrictamente reparse points (symlinks y junctions) para prevenir bucles infinitos.
- **Visualización Treemap:** Mapa visual interactivo del uso del disco y árbol jerárquico navegable.
- **Pipeline de duplicados:** Detección precisa en tres etapas (tamaño exacto → hash parcial de 16 KB → SHA-256 completo).
- **Reciclaje seguro:** Todo borrado de duplicados se canaliza exclusivamente hacia la **Papelera de reciclaje** (`SHFileOperationW` con `FOF_ALLOWUNDO`), con previsualización obligatoria (*dry run*).

### 4. ⚡ Gestor de Programas de Inicio (Fase 1)
- **Inventario completo:** Enumeración de claves de Registro `Run`/`RunOnce` (usuario, máquina de 64 y 32 bits `WOW6432Node`), accesos directos `.lnk` de Startup resueltos con COM (`IShellLinkW`), tareas programadas con disparadores de sesión/arranque (`ITaskService`) y servicios automáticos (`SCM`).
- **Verificación Authenticode:** Validación de firma digital en los binarios sin generar tráfico de red.
- **Gestión reversible:** Activación y desactivación no destructiva mediante `StartupApproved` y respaldos atómicos en JSON.

### 5. 🛡️ Optimizador Transaccional y Debloater
- **Perfiles según hardware:** Detección de gama del equipo (`LowEnd`, `MidRange`, `HighEnd`) ajustando configuraciones reales del sistema.
- **Rollback atómico:** Copia de seguridad obligatoria en `backup.json` con `sync_all()`, permitiendo revertir al 100% todos los cambios desde la aplicación o con el comando `--rollback`.
- **Desinstalador UWP/AppX:** Eliminación limpia de apps preinstaladas sin levantar consolas emergentes de PowerShell ni alterar componentes clave.

### 6. 🌐 Optimizador de Red y DNS
- **Medición de latencia en vivo:** Tests rápidos mediante ICMP Ping y TCP:53 a los resolutores públicos más seguros (Cloudflare, Quad9, Google, AdGuard, OpenDNS).
- **Aplicación nativa:** Configuración mediante la API tipada `SetInterfaceDnsSettings` y purga instantánea con `DnsFlushResolverCache`.

### 7. 🧩 Gestor de Drivers & Desinstalador Profundo
- **Diagnóstico PnP:** Inventario de dispositivos con `SetupAPI` y `CfgMgr32`, señalando códigos de error 28 y 43. Búsqueda de drivers WHQL verificados en Microsoft Update Catalog.
- **Desinstalador con escaneo de residuos:** Rastreo en Registro y disco tras la desinstalación nativa, con copias de respaldo previas en la carpeta `RegBackups`.

### 8. 📦 App Store & Herramientas
- **Catálogo de 50 aplicaciones esenciales:** 35 programas de escritorio con descargas directas HTTPS seguras y 15 apps UWP restaurables vía `winget msstore`.
- **Archivador integrado:** Compresión y extracción nativa de ficheros en formato ZIP, 7Z y TAR.GZ con telemetría de descompresión en vivo.

---

## 🎨 Personalización y Experiencia de Usuario

- **Ventana Frameless Nativa:** Barra de título minimalista con arrastre optimizado sobre el logo PNG (5 KB).
- **Diseño de navegación flexible:** Posibilidad de alternar entre barra superior horizontal (*Top Navigation*) y panel lateral contraíble (*Side Navigation*) desde Configuración.
- **10 Temas visuales integrados:** Modos claros, oscuros y temáticos auditados para cumplir estrictamente con el estándar de contraste **WCAG AA**.
- **Bilingüe:** Interfaz completa conmutador en tiempo real entre **Español** e **Inglés**.

---

## 🛠️ Requisitos de Compilación y Entorno

- **Sistema Operativo:** Windows 10 (1809+) o Windows 11 (x64).
- **Compilador:** Rust 1.93 o superior (Edición 2024).
- **Librerías del Sistema:** Microsoft Edge WebView2 Runtime (preinstalado en Windows 10/11).
- **Empaquetador (opcional):** Inno Setup 6 para generar el instalador ejecutable final.

---

## 💻 Comandos de Desarrollo

```powershell
# Clonar el proyecto
git clone https://github.com/tu-usuario/otterswiss.git
cd otterswiss

# Validar formato y lints estrictos
cargo fmt --check
cargo clippy --lib --bins --test vm_sistema -- -D warnings

# Ejecutar batería completa de pruebas unitarias y de seguridad
cargo test
cargo test --locked

# Lanzar en modo desarrollo (Modo estándar)
cargo run

# Compilar binario final optimizado
cargo build --release